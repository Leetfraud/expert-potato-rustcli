"""
Desktop Sticky Note Widget (Rust CLI edition)
-----------------------------------------------
Reads notes.json (the same file your expert-potato-rustcli app writes)
and shows today's notes in an always-on-top window pinned to the
top-right corner. Sits on top of your wallpaper, doesn't replace it.

HOW THIS TIES TO THE RUST APP:
- Log tasks with:  cli_app add "task text" --2026-07-20
  (use the date as the category, format YYYY-MM-DD), or
  cli_app add "task text" --today
- This widget filters notes.json for whatever category matches TODAY's
  date and displays them. Add a note for tomorrow's date today, and
  it'll show up automatically when tomorrow comes -- the widget re-checks
  the date on every poll, so it rolls over at midnight on its own.
- Click a task to tick it off. That flips its "done" flag in notes.json,
  so `cli_app today` will show it as [x] too -- the CLI and the widget
  share one source of truth.

SETUP:
1. Place this script in the SAME FOLDER as notes.json (the repo root,
   e.g. C:\\path\\to\\expert-potato-rustcli\\sticky_note.py), or set the
   NOTES_HOME environment variable to the directory containing notes.json.
2. Run:  python sticky_note.py
   (or double click if .py files are associated with pythonw.exe)

AUTO-START ON LOGIN:
1. Win + R -> shell:startup -> Enter
2. New shortcut, target:
   pythonw.exe "C:\\path\\to\\expert-potato-rustcli\\sticky_note.py"
"""

import ctypes
import json
import os
import sys
import tkinter as tk
from datetime import datetime

# Must run before any Tk object is created, or Tk's own DPI handling wins
# and the window renders blurry/undersized on a high-DPI display (e.g. the
# Surface's 3:2 UHD panel).
if sys.platform == "win32":
    try:
        ctypes.windll.shcore.SetProcessDpiAwareness(2)  # PROCESS_PER_MONITOR_DPI_AWARE
    except (AttributeError, OSError):
        try:
            ctypes.windll.user32.SetProcessDPIAware()
        except (AttributeError, OSError):
            pass

POLL_MS = 1500

_notes_home = os.environ.get("NOTES_HOME")
if _notes_home:
    NOTES_PATH = os.path.join(_notes_home, "notes.json")
else:
    NOTES_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "notes.json")


def load_notes():
    """Returns the parsed note list, [] if the file is missing, or None on a read/parse error."""
    if not os.path.exists(NOTES_PATH):
        return []
    try:
        with open(NOTES_PATH, "r", encoding="utf-8") as f:
            return json.load(f)
    except (json.JSONDecodeError, OSError):
        return None


def get_today_tasks():
    """Returns (weekday, date_str, tasks) where tasks is a list of
    (full_file_index, content, done) for today's category, or None for
    tasks if notes.json couldn't be read at all."""
    today = datetime.now().strftime("%Y-%m-%d")
    weekday = datetime.now().strftime("%A")

    notes = load_notes()
    if notes is None:
        return weekday, today, None

    tasks = [
        (i, n.get("content", ""), bool(n.get("done", False)))
        for i, n in enumerate(notes)
        if n.get("category") == today
    ]
    return weekday, today, tasks


def toggle_done(index):
    """Flip the done flag on note `index` (the full-file index) and write
    back atomically (tmp file + os.replace) so the CLI never sees a
    half-written file."""
    notes = load_notes()
    if not notes or index >= len(notes):
        return
    notes[index]["done"] = not bool(notes[index].get("done", False))

    tmp_path = NOTES_PATH + ".tmp"
    with open(tmp_path, "w", encoding="utf-8") as f:
        json.dump(notes, f, indent=2)
    os.replace(tmp_path, NOTES_PATH)


def poll_signature():
    """Changes when notes.json is touched OR the date rolls over, so a
    single polling loop covers both "notes changed" and "it's tomorrow now"."""
    try:
        mtime = os.path.getmtime(NOTES_PATH)
    except OSError:
        mtime = None
    today = datetime.now().strftime("%Y-%m-%d")
    return (mtime, today)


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

    state = {"signature": None, "user_moved": False}

    header = tk.Label(
        root, text="",
        font=("Segoe UI", 11, "bold"),
        bg=bg_color, fg="#333333", anchor="w", justify="left",
        padx=12,
    )
    header.pack(fill="x", pady=(10, 4))

    # Each task gets rendered as its own Label inside this frame so it can
    # be clicked individually -- a single joined text blob can't do that.
    body_frame = tk.Frame(root, bg=bg_color)
    body_frame.pack(fill="both", expand=True, padx=12, pady=(0, 10))

    def reposition():
        root.update_idletasks()
        width, height = root.winfo_width(), root.winfo_height()
        screen_w = root.winfo_screenwidth()
        margin = 24
        root.geometry(f"{width}x{height}+{screen_w - width - margin}+{margin}")

    def on_task_click(index):
        toggle_done(index)
        render(force=True)

    def render(force=False):
        sig = poll_signature()
        if not force and sig == state["signature"]:
            return
        state["signature"] = sig

        weekday, date_str, tasks = get_today_tasks()
        header.config(text=f"{weekday}  ·  {date_str}")

        for child in body_frame.winfo_children():
            child.destroy()

        if tasks is None:
            tk.Label(
                body_frame, text="Couldn't read notes.json.",
                font=("Segoe UI", 10), bg=bg_color, fg="#222222",
                anchor="w", justify="left", wraplength=320,
            ).pack(fill="x", anchor="w")
        elif not tasks:
            tk.Label(
                body_frame, text="No tasks logged for today.",
                font=("Segoe UI", 10), bg=bg_color, fg="#222222",
                anchor="w", justify="left", wraplength=320,
            ).pack(fill="x", anchor="w")
        else:
            for index, content, done in tasks:
                mark = "x" if done else " "
                fg = "#999999" if done else "#222222"
                font_spec = ("Segoe UI", 10, "overstrike") if done else ("Segoe UI", 10)
                lbl = tk.Label(
                    body_frame, text=f"[{mark}] {content}",
                    font=font_spec, bg=bg_color, fg=fg,
                    anchor="w", justify="left", wraplength=320, cursor="hand2",
                )
                lbl.pack(fill="x", anchor="w", pady=1)
                lbl.bind("<Button-1>", lambda _event, i=index: on_task_click(i))

        # Once the user has dragged the window, respect where they put it --
        # don't snap it back to the corner just because content changed.
        if not state["user_moved"]:
            reposition()
        else:
            root.update_idletasks()

    def start_move(event):
        root._drag_x, root._drag_y = event.x, event.y

    def do_move(event):
        state["user_moved"] = True
        x = root.winfo_pointerx() - root._drag_x
        y = root.winfo_pointery() - root._drag_y
        root.geometry(f"+{x}+{y}")

    header.bind("<Button-1>", start_move)
    header.bind("<B1-Motion>", do_move)

    def poll():
        # Other always-on-top apps (or a fullscreen window) can steal
        # topmost out from under us, so re-assert it on every tick.
        root.attributes("-topmost", True)
        render(force=False)
        root.after(POLL_MS, poll)

    render(force=True)
    poll()

    root.mainloop()


if __name__ == "__main__":
    build_note()
