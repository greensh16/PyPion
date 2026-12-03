# For development

## Local installation

Install pion-reader from a local checkout into a virtual environment (in
editable mode, so changes to the source are used without reinstalling):

```
python3 -m venv ~/.local/venv
source ~/.local/venv/bin/activate
git clone git@github.com:jmackey-astro/PyPion-dev.git
cd PyPion-dev/
python -m pip install -e .          # or -e ".[yt]" to include yt
```

The Silo python module is installed separately, see README.md.

Run the tests with `pytest tests` (needs the Silo module), and format the
code with `tools/format.sh` (yapf) before committing.

To build the package files locally (as the release workflow does):

```
python -m pip install build twine
python -m build
python -m twine check dist/*
```

## Releases on PyPI

Releases are uploaded to https://pypi.org/project/pion-reader/ by the
GitHub Actions workflow `.github/workflows/python-publish.yml`, using PyPI
trusted publishing (no passwords or API tokens).

One-time setup:

1. On PyPI (logged in), go to Account settings -> Publishing,
   https://pypi.org/manage/account/publishing/, and under "Add a new
   pending publisher" choose GitHub, with PyPI project name `pion-reader`,
   owner `jmackey-astro`, repository `PyPion-dev`, workflow
   `python-publish.yml` and environment `pypi`.  The project is created on
   PyPI by the first upload (after that the publisher is listed under the
   project's own settings).
2. In the GitHub repository: Settings -> Environments -> New environment
   `pypi`.  Optionally add required reviewers, so that each upload has to be
   approved.

To check that the package builds on GitHub without releasing it, start
the workflow by hand: Actions -> Upload Python Package -> Run workflow
(it builds and checks, and uploads only for a release).

To make a release:

1. Increase `version` in `pyproject.toml` (PyPI does not accept the same
   version twice), and merge to `main`.
2. On GitHub, create a release with a new tag `v<version>`, e.g. `v2.0.0`.
   Publishing the release starts the workflow, which checks that the tag
   matches the version, builds the package and uploads it to PyPI.
