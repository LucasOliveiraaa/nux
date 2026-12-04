# Nux documentation

The documentation is a book with two parts:

- **[Lessons](src/introduction.md)**: learn Nux step by step, from your
  first `nux sync` to writing recipes and running services.
- **[Reference](src/reference/README.md)**: every command, recipe function,
  build-system helper and setting, one page each.

The table of contents is [`src/SUMMARY.md`](src/SUMMARY.md). Every page is
plain Markdown, so you can read it right here on GitHub, or build the book
with [mdBook](https://rust-lang.github.io/mdBook/):

```sh
cargo install mdbook
mdbook serve docs --open      # from the repository root
```
