# Contributing to ENGRAM

Use the [development guide](docs/development.md) to build and run the checks. Start with a small issue or a focused patch. Describe the user workflow, the operating systems tested and any behavior that still needs validation.

- Include a regression test for a fix. Use temporary user data and synthetic provider responses.
- Keep authorization checks in Core. Test both denial and success paths. Document the scope of any new MCP tool.
- Add migrations instead of rewriting previously released ones. Include restart and upgrade tests for storage changes.
- Keep UI actions consistent with adapter capabilities. Attach synthetic screenshots for visual changes.
- Commit the generated command contract and relevant lockfiles. Exclude credentials, databases, memory exports and personal information.

By submitting code you agree to license it under the repository's MIT license. Follow the [code of conduct](CODE_OF_CONDUCT.md). For vulnerabilities use the [private reporting guidance](SECURITY.md).
