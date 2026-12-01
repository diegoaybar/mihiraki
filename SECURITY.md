# Security

Mihiraki reads comic archives from anywhere, so malformed files are part of its threat model: a zip, PNG or JPEG should never crash the app, hang it, or write outside the chosen output folder.

## Reporting

Please report vulnerabilities privately with GitHub's **Report a vulnerability** button on the Security tab of this repository, not in a public issue. Include a sample file if you can (a small, synthetic one, not a copyrighted comic). You'll get an answer within a week.

## Supported versions

Only the latest release gets fixes.

## What Mihiraki touches

- It reads the files you add and writes EPUBs to the folder you choose (or next to each comic), always through a `.part` file that is renamed when complete.
- CBR and CB7 archives are unpacked with the system `tar` into a private temporary folder that is removed afterwards.
- PDFs are parsed by the built-in reader in `core/src/pdf.rs`. Only page image streams are read; scripts, forms, fonts and embedded files are ignored, and nothing in the PDF is executed.
- Network access happens only when you look a series up on AniList, through the system `curl`, to `graphql.anilist.co`. Answers are cached in `~/Library/Caches/mihiraki`.
- Settings are stored in `~/Library/Application Support/mihiraki/settings.txt`.
