# For development

## Local installation

Install a stable Rust toolchain and a C linker, then install PyPion in
editable mode from a local checkout. Reinstall after editing Rust code.

```
python3 -m venv ~/.local/venv
source ~/.local/venv/bin/activate
git clone git@github.com:greensh16/PyPion.git
cd PyPion/
python -m pip install -e .          # or -e ".[yt]" to include yt
```

Install [C Silo](installation.md#install-the-default-c-silo-backend) for
the default reader and fixture tests. To exercise the Rusilo and yt paths
as well, run the test suite with both extras installed.

~~~bash
python -m pip install -e '.[yt]' pytest
MPLBACKEND=Agg python -m pytest tests
~~~

The fixture tests cover both layouts, including split format 2 snapshots
in 1D, 2D, and 3D. Format Python code with `tools/format.sh` (yapf)
before committing.

To build the package files locally (as the release workflow does):

```
python -m pip install build twine
python -m build
python -m twine check dist/*
```

## Bundled Rust reader

The PyPion wheel builds the `rust/rusilo` crate as `pypion.rusilo`.
It uses the native reader from
[Rusilo v0.1.2](https://github.com/greensh16/rusilo/tree/v0.1.2).
The crate and `src/pypion/refinement.py` retain the upstream Apache 2.0
license, as does `src/pypion/synthetic/`, which was ported from stellar-wind. The rest of the PyPion Python code uses the BSD 3-Clause license.

From the repository root, run the Rust tests and try the native CLI
against the bundled fixture.

```bash
cargo test --locked --manifest-path rust/rusilo/Cargo.toml
cargo run --locked --manifest-path rust/rusilo/Cargo.toml --bin rusilo-cli -- \
  rust/rusilo/tests/fixtures/rectilinear.silo
```

## Build the documentation

From the repository root, install the documentation dependencies and build
the HTML pages.

```bash
python -m pip install -r doc/requirements.txt
python -m sphinx -b html -W --keep-going -d build/docs-doctrees doc build/docs
```

Open `build/docs/index.html` to preview the result. The Documentation
workflow builds the HTML for documentation changes and attaches a preview.
Builds from the default branch publish to [GitHub Pages](https://www.sgreen.au/PyPion/).

## Publish a release from a tag

1. Update `version` in `pyproject.toml` and merge the release commit to
   `master`.
2. Push a matching tag such as `v2.1.0`. The workflow checks that the version
   matches and builds a source archive and native wheels. The wheel jobs
   smoke-test the bundled reader. The Linux x86-64 job also checks it
   against C Silo.
3. Once PyPI accepts the upload, the workflow publishes the GitHub release
   with generated notes and attaches the same wheels and source archive.

For a dry run, start **Release PyPion** from the Actions tab with **Run
workflow**. It builds and tests the distributions.

### PyPI Trusted Publishing

Configure the publisher under the PyPI project's Publishing settings with
project `pypion`, GitHub owner `greensh16`, repository `PyPion`, workflow
`python-publish.yml`, and environment `pypi`.
[PyPI publisher settings](https://pypi.org/manage/project/pypion/settings/publishing/)

### Zenodo archiving

Enable the PyPion repository in Zenodo's GitHub integration before the
release you want to archive. Zenodo will archive the published GitHub release
through that integration. [Enable a repository in Zenodo](https://help.zenodo.org/docs/vcs/enable-repository/)

Versions 2.0.0 and 2.0.1 were released as `pion-reader` (module
`pion_reader`) from the fork https://github.com/jmackey-astro/PyPion-dev.
Its last version, 2.0.2, depends on pypion and contains only a module
`pion_reader` that imports `pion_reader.X` as `pypion.X`.  pypion itself
must not contain `pion_reader`: pip would delete it when it upgrades
pion-reader 2.0.1 to 2.0.2.
