use std::env; // To read command line arguments
use chrono::{Local, NaiveDate};
use colored::*; // For colored terminal output


use serde::{Serialize, Deserialize};
#[derive(Serialize, Deserialize, Debug)]
struct Note{
    timestamp: String,
    category: String,
    content: String,
    #[serde(default)]
    done: bool,
}

// Walk up from the running exe until we find the dir containing Cargo.toml.
// Robust to the exe being built at any depth under target/ (debug, release,
// custom profiles) or moved, as long as it's still inside the repo checkout.
fn find_repo_root_from_exe() -> Option<std::path::PathBuf> {
    let exe = env::current_exe().ok()?;
    let mut dir = exe.parent()?;
    loop {
        if dir.join("Cargo.toml").is_file() {
            return Some(dir.to_path_buf());
        }
        dir = dir.parent()?;
    }
}

// Resolution order: $NOTES_HOME env var -> walk up from the exe to find
// Cargo.toml -> the manifest dir baked in at compile time -> cwd as a last
// resort. This keeps notes.json anchored to the repo even if the exe is run
// from an unrelated directory or moved within the checkout.
fn data_root() -> std::path::PathBuf {
    if let Ok(dir) = env::var("NOTES_HOME") {
        if !dir.trim().is_empty() {
            return std::path::PathBuf::from(dir);
        }
    }

    if let Some(dir) = find_repo_root_from_exe() {
        return dir;
    }

    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if manifest_dir.is_dir() {
        return manifest_dir;
    }

    env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
}

fn notes_path() -> std::path::PathBuf {
    data_root().join("notes.json")
}

fn notes_html_path() -> std::path::PathBuf {
    data_root().join("notes.html")
}

// Every command reads notes through here. A missing/empty file is a normal
// empty journal. A file that fails to parse is NOT treated as empty --
// silently returning Vec::new() there is how the old code destroyed a whole
// journal the moment notes.json got corrupted (the next `add` would just
// write the empty vec back over it). Instead we back the bad file up and
// refuse to touch it.
fn load_notes() -> Result<Vec<Note>, String> {
    let path = notes_path();

    let data = match std::fs::read_to_string(&path) {
        Ok(d) => d,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("Failed to read {}: {}", path.display(), e)),
    };

    if data.trim().is_empty() {
        return Ok(Vec::new());
    }

    match serde_json::from_str::<Vec<Note>>(&data) {
        Ok(notes) => Ok(notes),
        Err(parse_err) => {
            let backup_name = format!("notes.corrupt-{}.json", Local::now().format("%Y%m%d-%H%M%S"));
            let backup_path = data_root().join(&backup_name);
            match std::fs::write(&backup_path, &data) {
                Ok(_) => Err(format!(
                    "notes.json is corrupt ({}). Original content backed up to {}. Refusing to write until this is resolved.",
                    parse_err,
                    backup_path.display()
                )),
                Err(backup_err) => Err(format!(
                    "notes.json is corrupt ({}), and backing it up to {} ALSO failed ({}). Nothing was touched.",
                    parse_err,
                    backup_path.display(),
                    backup_err
                )),
            }
        }
    }
}

// Load notes or exit non-zero with a clear message -- used by every command
// that touches notes.json so a corrupt file can never be silently papered over.
fn load_notes_or_exit() -> Vec<Note> {
    match load_notes() {
        Ok(notes) => notes,
        Err(e) => {
            eprintln!("{} {}", "❌ Error:".red().bold(), e);
            std::process::exit(1);
        }
    }
}

// Write-tmp-then-rename so a crash or power loss mid-write can never leave
// notes.json half-written; the rename is atomic on the same filesystem.
fn save_notes(notes: &[Note]) -> Result<(), String> {
    let path = notes_path();
    let tmp_path = data_root().join("notes.json.tmp");

    let json = serde_json::to_string_pretty(notes).map_err(|e| format!("Failed to serialize notes: {}", e))?;
    std::fs::write(&tmp_path, json).map_err(|e| format!("Failed to write {}: {}", tmp_path.display(), e))?;
    std::fs::rename(&tmp_path, &path).map_err(|e| format!("Failed to finalize {}: {}", path.display(), e))?;

    Ok(())
}

fn save_notes_or_exit(notes: &[Note]) {
    if let Err(e) = save_notes(notes) {
        eprintln!("{} {}", "❌ Error:".red().bold(), e);
        std::process::exit(1);
    }
}

// True only for a strict, zero-padded YYYY-MM-DD. chrono's %Y-%m-%d parsing
// is lenient about missing zero padding (it'll happily parse "2026-7-20"),
// so we round-trip: parse, then reformat, and compare against the original.
fn is_strict_date(s: &str) -> bool {
    match NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        Ok(d) => d.format("%Y-%m-%d").to_string() == s,
        Err(_) => false,
    }
}

fn warn_if_malformed_date_category(category: &str) {
    let starts_with_digit = category.chars().next().is_some_and(|c| c.is_ascii_digit());
    if starts_with_digit && !is_strict_date(category) {
        println!(
            "{} category '{}' looks like a date but isn't strict YYYY-MM-DD (e.g. use '2026-07-20', not '2026-7-20') -- the sticky-note widget will NOT match it.",
            "⚠️  Warning:".yellow().bold(),
            category
        );
    }
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}


fn main() {
    // 1. Collect what the user typed into a list (Vector)
    let args: Vec<String> = env::args().collect();


    // 2. Check if they actually gave us a command
    if args.len() < 2 {
        print_help();
        return;
    }



    let command = args[1].as_str();


    // 3. Decide what to do based on the command
    match command {
        "add" => add_note(&args),
        "list" => {
            let filter = args.iter().skip(2)
                .find(|a| a.starts_with("--"))
                .map(|a| a.trim_start_matches("--").to_string());
            list_notes(filter.as_deref());
        }
        "today" => {
            let today = Local::now().format("%Y-%m-%d").to_string();
            list_notes(Some(&today));
        }
        "clear" => clear_notes(&args),
        "search" => search_notes(&args),
        "delete" => delete_note(&args),
        "done" => set_done(&args, true),
        "undone" => set_done(&args, false),
        "export" => export_notes(&args),
        "where" => println!("{}", notes_path().display()),
        "help" | "--help" | "-h" => print_help(),
        _ => {
            println!("Unknown command: '{}'.\n", command);
            print_help();
        }
    }
}

fn print_help() {
    println!("{}", "Expert Potato Notes CLI".bold().cyan());
    println!("Usage: cli_app <command> [args]\n");
    println!("Commands:");
    println!("  add \"text\" --YYYY-MM-DD   Add a note dated for that day");
    println!("  add \"text\" --today       Add a note dated today");
    println!("  add \"text\" --category    Add a note under an arbitrary category");
    println!("  list                      List every note");
    println!("  list --YYYY-MM-DD         List notes for one day");
    println!("  today                     List today's notes (same as list --<today>)");
    println!("  search <word(s)>          Search content/category (multi-word)");
    println!("  done <n> / undone <n>     Toggle a note's completion (n = full-list index)");
    println!("  delete <n>                Delete a note (n = full-list index)");
    println!("  export [--today]          Export notes to notes.html");
    println!("  clear --yes               Permanently delete ALL notes (requires --yes/-y)");
    println!("  where                     Print the resolved notes.json path");
    println!("  help                      Show this message");
}



    fn add_note(args: &[String]) {
    // 1. Find the flag token (anything starting with "--") that names the
    //    category, tracking its INDEX so only that exact token gets excluded
    //    from the content -- everything else, including words that start
    //    with a single hyphen, survives verbatim.
    let category_idx = args.iter().enumerate().skip(2)
        .find(|(_, a)| a.starts_with("--"))
        .map(|(i, _)| i);

    let category: String = match category_idx {
        Some(i) if args[i] == "--today" => Local::now().format("%Y-%m-%d").to_string(),
        Some(i) => args[i].trim_start_matches("--").to_string(),
        None => "general".to_string(),
    };

    // 2. Everything else is content, in original order.
    let content = args.iter().enumerate().skip(2)
        .filter(|(i, _)| Some(*i) != category_idx)
        .map(|(_, a)| a.clone())
        .collect::<Vec<String>>()
        .join(" ");

    // 3. Make sure they actually typed something
    if content.trim().is_empty() {
        println!("{}", "❌ Error: What is the note content?".red());
        return;
    }

    warn_if_malformed_date_category(&category);

    // 4. Create the note
    let new_note = Note {
        timestamp: Local::now().format("%d-%m-%Y %H:%M:%S").to_string(),
        category: category.to_uppercase(),
        content,
        done: false,
    };

    // 5. Read the existing notes (refuses and exits if the file is corrupt)
    let mut notes = load_notes_or_exit();

    // 6. Add the new note and save atomically
    notes.push(new_note);
    save_notes_or_exit(&notes);

    println!("✅ Note added to JSON database!");
}

    fn list_notes(filter_category: Option<&str>) {
        let notes = load_notes_or_exit();

        if notes.is_empty() {
            println!("{}", "Your journal is empty. Add a note first!".yellow());
            return;
        }

        // Note numbers are always the index into the FULL file, even when
        // filtered, so `delete N` / `done N` mean the same thing regardless
        // of which view (list / today / list --date) showed you that N.
        let indices: Vec<usize> = notes.iter().enumerate()
            .filter(|(_, n)| filter_category.map_or(true, |f| n.category.eq_ignore_ascii_case(f)))
            .map(|(i, _)| i)
            .collect();

        if indices.is_empty() {
            println!("{}", format!("No notes found for '{}'.", filter_category.unwrap_or("")).yellow());
            return;
        }

        println!("\n--- {} ---", "Your Digital Journal".bold().cyan());

        for &i in &indices {
            let note = &notes[i];
            if note.done {
                let line = format!(
                    "{}. [x] [{}] [{}] {}",
                    i + 1, note.timestamp, note.category, note.content
                );
                println!("{}", line.dimmed().strikethrough());
            } else {
                println!(
                    "{}. [ ] [{}] [{}] {}",
                    (i + 1).to_string().yellow(),
                    note.timestamp.bright_black(),
                    note.category.green().bold(),
                    note.content.white()
                );
            }
        }
    }


    fn delete_note(args: &[String]) {
    if args.len() < 3 {
        println!("{}", "Usage: cli_app delete <number>".yellow());
        return;
    }

    // 1. Parse the string "2" into the number 2
    let target_index: usize = match args[2].parse() {
        Ok(num) => num,
        Err(_) => {
            println!("{}", "❌ Error: Please provide a valid number!".red());
            return;
        }
    };

    // 2. Read the current notes
    let mut notes = load_notes_or_exit();

    // 3. Safety Check: Is the number within the list?
    if target_index == 0 || target_index > notes.len() {
        println!("❌ Error: Note #{} does not exist. (Total notes: {})", target_index, notes.len());
        return;
    }

    // 4. Remove the item (Human 1 = Computer 0) and save atomically
    let removed = notes.remove(target_index - 1);
    save_notes_or_exit(&notes);

    println!("🗑️  Note: \"{}\" deleted successfully.", removed.content.red());
}



    fn clear_notes(args: &[String]) {
        let confirmed = args.iter().skip(2).any(|a| a == "--yes" || a == "-y");
        let notes = load_notes_or_exit();

        if notes.is_empty() {
            println!("{}", "Nothing to clear -- your journal is already empty.".yellow());
            return;
        }

        if !confirmed {
            println!(
                "{} this would permanently delete {} note(s). Re-run with --yes (or -y) to confirm.",
                "⚠️  Warning:".yellow().bold(),
                notes.len()
            );
            return;
        }

        match std::fs::remove_file(notes_path()) {
            Ok(_) => println!("✅ All {} note(s) cleared!", notes.len()),
            Err(e) => println!("clearance failed: {}", e),
        }
    }


    fn search_notes(args: &[String]) {
    if args.len() < 3 {
        println!("Usage: cli_app search <word(s)>");
        return;
    }
    // Join every remaining arg so multi-word searches aren't silently
    // truncated to args[2].
    let target = args[2..].join(" ");
    let target_lower = target.to_lowercase();

    let notes = load_notes_or_exit();

    println!("Searching for: '{}'...", target);
    for (i, note) in notes.iter().enumerate() {
        if note.content.to_lowercase().contains(&target_lower) ||
           note.category.to_lowercase().contains(&target_lower) {
            let marker = if note.done { "[x]" } else { "[ ]" };
            println!("🎯 {}. {} [{}] [{}] {}",
                i + 1,
                marker,
                note.timestamp.bright_black(),
                note.category.green(),
                note.content
            );
        }
    }
}

    fn set_done(args: &[String], done: bool) {
        if args.len() < 3 {
            let verb = if done { "done" } else { "undone" };
            println!("{}", format!("Usage: cli_app {} <number>", verb).yellow());
            return;
        }

        let target_index: usize = match args[2].parse() {
            Ok(num) => num,
            Err(_) => {
                println!("{}", "❌ Error: Please provide a valid number!".red());
                return;
            }
        };

        let mut notes = load_notes_or_exit();

        if target_index == 0 || target_index > notes.len() {
            println!("❌ Error: Note #{} does not exist. (Total notes: {})", target_index, notes.len());
            return;
        }

        notes[target_index - 1].done = done;
        save_notes_or_exit(&notes);

        let marker = if done { "[x]".green() } else { "[ ]".normal() };
        println!("{} Note #{} marked {}: {}", marker, target_index, if done { "done" } else { "not done" }, notes[target_index - 1].content);
    }


fn export_notes(args: &[String]) {
    let today_only = args.iter().skip(2).any(|a| a == "--today");
    let today_str = Local::now().format("%Y-%m-%d").to_string();

    let notes = load_notes_or_exit();
    let filtered: Vec<&Note> = notes.iter()
        .filter(|n| !today_only || n.category.eq_ignore_ascii_case(&today_str))
        .collect();

    if filtered.is_empty(){
        println!("No notes found to export.");
        return;
    }
    let mut html = String::from("<!DOCTYPE html><html><head><meta charset='utf-8'>");
    html.push_str("<title>Expert Potato Notes</title>");
    html.push_str("<style>body { font-family: sans-serif; padding: 50px; background: #fafafa; } .card { background: white; padding: 20px; border-radius: 10px; box-shadow: 0 4px 6px rgba(0,0,0,0.1); max-width: 600px; margin: auto; } h1 { color: #2c3e50; border-bottom: 2px solid #3498db; } ul { list-style: none; padding: 0; } li { padding: 10px 0; border-bottom: 1px solid #eee; } .date { font-weight: bold; color: #3498db; margin-right: 10px; } .done { text-decoration: line-through; color: #999; }</style>");
    html.push_str("</head><body><div class='card'><h1>📝 My Notes</h1><ul>");


    let mut count = 0;
    // Just ONE loop through the notes
    for note in &filtered {
        count += 1;
        let li_class = if note.done { " class='done'" } else { "" };
        html.push_str(&format!(
            "<li{}><span class='date'>[{}]</span> <span class='cat'>[{}]</span> {}</li>",
            li_class,
            html_escape(&note.timestamp),
            html_escape(&note.category),
            html_escape(&note.content)
        ));
    }

    html.push_str("</ul></div></body></html>");

    if let Err(e) = std::fs::write(notes_html_path(), &html) {
        eprintln!("{} Failed to write HTML file: {}", "❌ Error:".red().bold(), e);
        std::process::exit(1);
    }
    println!("✅ Exported {} notes to notes.html", count);
}
