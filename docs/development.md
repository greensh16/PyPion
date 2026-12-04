# Development and releases

## Repository layout

- `src/` contains the Rust reader, CLI, and PyO3 bindings.
- `python/rusilo/` contains the Python package, and `python/tests/` contains
  its tests.
- `tests/` contains the Rust integration tests and small Silo files in
  `tests/fixtures/`.
- `examples/` contains Rust and Python examples, and `docs/` contains this
  Sphinx site.

## Build and test

Run these commands from the repository root.

```bash
cargo build --locked
cargo check --locked
cargo test --locked
```

To run a single test, pass its name to `cargo test --locked`. For the Python
extension and tests, see the [Python development guide](python-usage.md#development).

If you have the BN_grad simulation files, run the optional comparison
against the native reader with an [HDF5-enabled libsilo build](rust-usage.md#hdf5-and-api-documentation).
The test defaults to the sample in `BN_grad/`. Set `RUSILO_BN_GRAD_FILE` to
point it at a different location for that sample.

```bash
cargo test --locked --features ffi --test debug_variable_extraction -- --ignored
```

## Build the documentation

```bash
python -m pip install -r docs/requirements.txt
python -m sphinx -b html -W --keep-going -d target/doctrees docs target/docs
```

The documentation workflow uploads the HTML as `documentation-html` and
deploys builds from the default branch to GitHub Pages. Set the Pages source
to **GitHub Actions** when configuring hosting. The `github-pages`
environment shows the deployment URL. [GitHub Pages setup guide](https://docs.github.com/en/pages/getting-started-with-github-pages/configuring-a-publishing-source-for-your-github-pages-site)

The repository also has a `.readthedocs.yaml` configuration for Read the Docs
hosting and pull request previews. [Read the Docs Git integration](https://docs.readthedocs.com/platform/stable/reference/git-integration.html)

## Publish a release

1. Update the version in `Cargo.toml` and `setup.py`, and run `cargo check`
   to refresh `Cargo.lock`. Commit the version changes.
2. Push the commit and a tag matching the package version, such as `v0.2.0`.
3. Watch the release workflow. It builds and tests a source archive and wheels
   for Apple Silicon macOS, Linux x86-64, and Linux ARM64. It publishes them to
   PyPI, then attaches the same files to a GitHub release with generated notes.

The release workflow also has a manual build and test mode on the Actions tab.
[Release workflow](https://github.com/greensh16/rusilo/actions/workflows/release.yml)

PyPI Trusted Publishing uses project `rusilo`, GitHub owner `greensh16`,
repository `rusilo`, workflow `release.yml`, and environment `pypi`. A new
PyPI project starts with a pending publisher. [PyPI Trusted Publishing](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/)
