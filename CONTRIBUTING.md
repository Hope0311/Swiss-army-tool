# Contributing

Thanks for helping! 

## Ground rules
- **Offline only.** No network calls, CDNs, telemetry or updaters. Libraries, fonts and workers must be bundled.
- **Least privilege.** A module asks for as few permissions as it can. Don't loosen the CSP or the module sandbox.
- **Plain-English messages** for anything a user sees.

## Workflow
1. Open an issue for anything larger than a small fix.
2. Fork, branch from `main`, make focused commits.
3. Run the checks for what you touched:
   - Core: `cd OfficeKit2/core/src-tauri && cargo test --lib`, and `npm run check` in `OfficeKit2/core`
   - A module: `npm test` and `svelte-check` in `OfficeKit2/modules-src/<id>`, plus `okpack check`
4. If you change a module's source, **rebuild and commit its `OfficeKit2/modules/<id>/` output** too.
5. If you change the SDK or API, update `OfficeKit2/docs/module-api.md` and `docs/api-changes.md`.
6. Open a pull request describing what changed and how you tested it.

By contributing you agree your work is licensed under the [MIT License](LICENSE).
