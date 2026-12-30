---
name: app-mcp-tools-files
description: File tool descriptions for the app MCP (list_shared_folders · list_files · read_file · write_file) for the folders the user shared on the Files screen and the app's default folder.
---
# File tools

Reads and writes text files in the folders the user shared with tting-task-manager on the Files screen, and in the app's own default folder. Nothing outside those folders can be reached. A path is always a shared folder (`root`) plus a place under it (`path`), with `/` between names. These tools cannot move, rename or delete: tell the user to do that on the Files screen. The file plugins that come with the app open these same files: Docs opens `.md`, Sheets opens `.csv`, Slides opens `.slides.md` (slides are split at `---` lines), and Notepad opens other text files, so a file you write shows up there.

## list_shared_folders
Lists the folders you can work in. Each item has `path` (use it as `root`), `name`, `exists`, and `builtin` (true for the default folder, which is always there).

## list_files
Lists the files and folders in one place. Each item has `name`, `kind` (`file` or `dir`), `size`, `modified_ms`, `hidden`. `more` is true when the folder has more entries than were returned.

## list_files.args.root
A shared folder: a `path` from `list_shared_folders`.

## list_files.args.dir
A place under the folder, such as `docs/weekly`. Leave empty for the folder itself.

## read_file
Reads a text file. Returns `text`, `modified_ms` and `size`. Fails for files that are not text or are larger than 1 MB.

## read_file.args.root
A shared folder: a `path` from `list_shared_folders`.

## read_file.args.path
The file under that folder, such as `docs/weekly/report.md`.

## write_file
Writes the whole text of a file, replacing what was there. A file that does not exist yet is created (its folder must exist). To change a file that already has text, read it first and pass its `modified_ms` as `expect_ms`; without it nothing is written. Fails for files that are not text, and for text larger than 1 MB.

## write_file.args.root
A shared folder: a `path` from `list_shared_folders`.

## write_file.args.path
The file under that folder.

## write_file.args.text
The full new text of the file.

## write_file.args.expect_ms
The `modified_ms` you got from `read_file`. Leave it out only for a new or empty file. If the file changed since then, nothing is written and the tool fails: read it again and redo your change.
