use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind},
    style::{self, Stylize},
    terminal::{self, ClearType},
    ExecutableCommand, QueueableCommand,
};
use std::{
    env,
    fs::File,
    io::{self, BufRead, BufReader, Stdout, Write},
    time::Duration,
};

fn main() -> io::Result<()> {
    // 1. Parse Arguments
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: {} <filename>", args.get(0).unwrap_or(&"rust_less".to_string()));
        std::process::exit(1);
    }
    let filename = &args[1];

    // 2. Load File Content
    let lines = read_lines(filename)?;

    // 3. Setup Terminal
    let mut stdout = io::stdout();
    terminal::enable_raw_mode()?; // Capture input directly
    stdout.execute(terminal::EnterAlternateScreen)?; // Switch to new buffer
    stdout.execute(cursor::Hide)?; // Hide the blinking cursor

    // 4. Run the Event Loop
    // We wrap this in a result to ensure we can cleanup even if an error occurs
    let result = run_pager(&mut stdout, &lines, filename);

    // 5. Cleanup / Restore Terminal
    stdout.execute(cursor::Show)?;
    stdout.execute(terminal::LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;

    if let Err(e) = result {
        eprintln!("Error: {}", e);
    }

    Ok(())
}

fn read_lines(path: &str) -> io::Result<Vec<String>> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    // Collect all lines into a Vector (Simplest approach for an MVP)
    reader.lines().collect()
}

fn run_pager(stdout: &mut Stdout, lines: &[String], filename: &str) -> io::Result<()> {
    let mut view_offset = 0; // The index of the top line currently visible

    loop {
        // Get terminal size
        let (cols, rows) = terminal::size()?;
        let height = rows as usize;
        let width = cols as usize;
        
        // We reserve the last row for the status bar
        let content_height = height.saturating_sub(1); 

        // --- RENDER START ---
        stdout.queue(terminal::Clear(ClearType::All))?;
        stdout.queue(cursor::MoveTo(0, 0))?;

        for i in 0..content_height {
            if let Some(line) = lines.get(view_offset + i) {
                // Truncate line safely to fit screen width (prevent wrapping messiness)
                // We use chars().take() to handle UTF-8 characters properly
                let truncated: String = line.chars().take(width).collect();
                stdout.queue(style::Print(truncated))?;
            } else {
                // Print `~` for empty lines past the end of the file (like vim/less)
                stdout.queue(style::Print("~".dark_grey()))?;
            }
            stdout.queue(cursor::MoveToNextLine(1))?;
        }

        draw_status_bar(stdout, filename, view_offset, lines.len(), rows, cols)?;
        stdout.flush()?; // Actually push the queued commands to the terminal
        // --- RENDER END ---

        // --- INPUT HANDLING ---
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        // Quit
                        KeyCode::Char('q') | KeyCode::Esc => break,
                        
                        // Scroll Down (Arrow Down or Vim 'j')
                        KeyCode::Down | KeyCode::Char('j') => {
                            if view_offset < lines.len().saturating_sub(content_height) {
                                view_offset += 1;
                            }
                        }
                        
                        // Scroll Up (Arrow Up or Vim 'k')
                        KeyCode::Up | KeyCode::Char('k') => {
                            if view_offset > 0 {
                                view_offset -= 1;
                            }
                        }

                        // Page Down (Space or PageDown)
                        KeyCode::PageDown | KeyCode::Char(' ') => {
                            view_offset = (view_offset + content_height)
                                .min(lines.len().saturating_sub(content_height));
                        }

                        // Page Up (b or PageUp)
                        KeyCode::PageUp | KeyCode::Char('b') => {
                            view_offset = view_offset.saturating_sub(content_height);
                        }

                        // Jump to Start (g)
                        KeyCode::Char('g') | KeyCode::Home => view_offset = 0,

                        // Jump to End (G)
                        KeyCode::Char('G') | KeyCode::End => {
                            view_offset = lines.len().saturating_sub(content_height);
                        }

                        _ => {}
                    }
                }
            }
        }
    }
    Ok(())
}

fn draw_status_bar(
    stdout: &mut Stdout,
    filename: &str,
    offset: usize,
    total: usize,
    rows: u16,
    cols: u16,
) -> io::Result<()> {
    stdout.queue(cursor::MoveTo(0, rows - 1))?;
    
    let status_text = format!("{} - Line {}/{}", filename, offset + 1, total);
    let padding_len = (cols as usize).saturating_sub(status_text.len());
    let padded_status = format!("{}{}", status_text, " ".repeat(padding_len));

    // Render with inverted colors (White background, Black text)
    stdout.queue(style::PrintStyledContent(padded_status.negative()))?;
    Ok(())
}