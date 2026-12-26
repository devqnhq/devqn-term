# Same names

Read this before changing how targets are chosen or compared.

- **Two transfers to one file never run together.** `spot` is the same for everything that ends in one file, whatever tab
  it goes through.
- **Numbered names:** `claim` reserves "file (1)" first, and only then the app looks whether it exists. The other way
  round, two downloads take the same number.
- **Something is there already:** uploads and downloads ask in the same window, unless the user chose an answer for all in
  the settings.
- **Starting is not agreeing:** a skipped file, or one whose question was closed, asks again when it is started (`agreed`).
- **It may appear later:** `fresh` says that nothing had the name when it was chosen. Such a download never replaces
  anything: `put` creates the final name first, and takes the next number if that fails.
- **Upper and lower case:** Windows and its servers do not tell "A.txt" from "a.txt". `Names` keeps both spellings and
  asks the server (`caseless`). If that cannot be found out, as in `/`, it assumes they are the same: two names too many
  are better than one file too few.
- **Hidden files:** many FTP servers do not list names that start with a dot. Ask for the file itself (`unlisted`,
  `exists_quick`) before you call it new.
- **One file under two names:** links and two sessions of one server can make source and target the same file, and writing
  would empty it. `one_file` creates a small file on one side and looks for it on the other, then compares contents.
- New file and rename never replace something, even if the list on screen is old.
