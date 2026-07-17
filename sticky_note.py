"""
Desktop Sticky Note Widget (Rust CLI edition)
-----------------------------------------------
Reads notes.json (the same file your expert-potato-rustcli app writes)
and shows today's notes in an always-on-top window pinned to the
top-right corner. Sits on top of your wallpaper, doesn't replace it.

HOW THIS TIES TO THE RUST APP:
- Log tasks with:  cargo run -- add "task text" --2026-07-20
  (use the date as the category, format YYYY-MM-DD)
- This widget filters notes.json for whatever category matches TODAY's
  date and displays them. Add a note for tomorrow's date today, and
  it'll show up automatically when tomorrow comes.

SETUP:
1. Place this script in the SAME FOLDER as notes.json (the repo root,
   e.g. C:\\path\\to\\expert-potato-rustcli\\sticky_note.py)
   -- or edit NOTES_PATH below to point at it explicitly.
2. Run:  python sticky_note.py
   (or double click if .py files are associated with pythonw.exe)

AUTO-START ON LOGIN:
1. Win + R -> shell:startup -> Enter
2. New shortcut, target:
   pythonw.exe "C:\\path\\to\\expert-potato-rustcli\\sticky_note.py"
"""

import json
import os
import tkinter as tk
from datetime import datetime

# Point this at notes.json if the script isn't sitting next to it
NOTES_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "notes.json")


def get_today_notes():
    today = datetime.now().strftime("%Y-%m-%d")
    weekday = datetime.now().strftime("%A")

    if not os.path.exists(NOTES_PATH):
        return weekday, today, ["No notes.json found yet.",
                                 "Add tasks with the Rust CLI first."]

    try:
        with open(NOTES_PATH, "r", encoding="utf-8") as f:
            notes = json.load(f)
    except (json.JSONDecodeError, OSError):
        return weekday, today, ["Couldn't read notes.json."]

    todays = [n["content"] for n in notes if n.get("category") == today]

    if not todays:
        todays = ["No tasks logged for today."]

    return weekday, today, todays


def build_note():
    root = tk.Tk()
    root.title("Sticky Note")
    root.overrideredirect(True)
    root.attributes("-topmost", True)
    try:
        root.attributes("-alpha", 0.95)
    except tk.TclError:
        pass

    bg_color = "#FFF59D"
    root.configure(bg=bg_color)

    weekday, date_str, tasks = get_today_notes()

    header = tk.Label(
        root, text=f"{weekday}  ·  {date_str}",
        font=("Segoe UI", 11, "bold"),
        bg=bg_color, fg="#333333", anchor="w", justify="left",
        padx=12,
    )
    header.pack(fill="x", pady=(10, 4))

    body_text = "\n".join(f"- {t}" for t in tasks)
    body = tk.Label(
        root, text=body_text,
        font=("Segoe UI", 10), bg=bg_color, fg="#222222",
        anchor="w", justify="left", padx=12, wraplength=320,
    )
    body.pack(fill="x", pady=(0, 10))

    refresh_btn = tk.Button(
        root, text="⟳", command=lambda: refresh(root, header, body),
        bg=bg_color, fg="#555555", bd=0, font=("Segoe UI", 9),
        activebackground="#eeee88", cursor="hand2",
    )
    refresh_btn.place(x=-24, y=-1, anchor="ne", relx=1.0)

    close_btn = tk.Button(
        root, text="x", command=root.destroy,
        bg=bg_color, fg="#555555", bd=0, font=("Segoe UI", 9),
        activebackground="#eeee88", cursor="hand2",
    )
    close_btn.place(x=-1, y=-1, anchor="ne", relx=1.0)

    root.update_idletasks()
    width, height = root.winfo_width(), root.winfo_height()
    screen_w = root.winfo_screenwidth()
    margin = 24
    root.geometry(f"{width}x{height}+{screen_w - width - margin}+{margin}")

    def start_move(event):
        root._drag_x, root._drag_y = event.x, event.y

    def do_move(event):
        x = root.winfo_pointerx() - root._drag_x
        y = root.winfo_pointery() - root._drag_y
        root.geometry(f"+{x}+{y}")

    header.bind("<Button-1>", start_move)
    header.bind("<B1-Motion>", do_move)

    root.mainloop()


def refresh(root, header, body):
    weekday, date_str, tasks = get_today_notes()
    header.config(text=f"{weekday}  ·  {date_str}")
    body.config(text="\n".join(f"- {t}" for t in tasks))
    root.update_idletasks()
    width, height = root.winfo_width(), root.winfo_height()
    screen_w = root.winfo_screenwidth()
    margin = 24
    root.geometry(f"{width}x{height}+{screen_w - width - margin}+{margin}")


if __name__ == "__main__":
    build_note()
