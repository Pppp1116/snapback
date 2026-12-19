# Snapback

Snapback aims to be a free, open-source file backup tool for Linux. Its main purpose is to save files safely and securely.
For the full list of commands, I recommend looking at the [Commands](src/main.rs#L20-L41) enum.

# Commands

To back up a file or folder, run `snapback new [path]`.
You can also use `snapback backup [path]`. If no path is specified, the current directory is backed up.

To restore a backed-up item, run `snapback restore <name>`.

To list all backed-up items, run `snapback list`.

To check the details of an item, run `snapback inspect <name>`.

**Destructive command.** To remove an item from the backup, run `snapback remove <name>`.

To update a backup, run `snapback update [path]`. If no path is specified, the current directory is used.

### Motivation

This project aims to be relatively serious so I can improve my skills.

## License

Snapback is licensed under the [Mozilla Public License 2.0](LICENSE). The `encode_macro` crate is licensed under the [MIT License](encode_macro/LICENSE).

