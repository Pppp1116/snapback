# Snapback

Snapback aims to be a free, open-source file backup tool for Linux. Its main purpose is to save files safely and securely.
For the full list of commands, I recommend looking at the [Commands](src/main.rs#L28-L53) and [ConfigCommand](src/main.rs#L20-L26) enums.

> [!WARNING]
> Folder support is experimental and still in active development. Folder backups, updates, and restoration may be incomplete or unreliable. Do not rely on Snapback as your only backup for important directories.

# Commands

To back up a file or folder, run `snapback new [path]`.
You can also use `snapback backup [path]`. If no path is specified, the current directory is backed up.

To restore a backed-up item, run `snapback restore <name>`.

To list all backed-up items, run `snapback list`.

To check the details of an item, run `snapback inspect <name>`.

**Destructive command.** To remove an item from the backup, run `snapback remove <name>`.

To update a backup, run `snapback update [path]`. If no path is specified, the current directory is used.

### Configuration

To display the current backup directory, run `snapback config show-dir` or `snapback config dir`.

To change the backup directory, run `snapback config set-path <path>` or `snapback config set <path>`.
The path must be an existing directory. Snapback saves the setting for future commands. If you want to use your existing backups from the new directory, move them there manually.

For example, `snapback config set-path /mnt/backups` selects `/mnt/backups` as the backup directory.

### Motivation

This project aims to be relatively serious so I can improve my skills.

## License

Snapback is licensed under the [Mozilla Public License 2.0](LICENSE). The `encode_macro` crate is licensed under the [MIT License](encode_macro/LICENSE).

