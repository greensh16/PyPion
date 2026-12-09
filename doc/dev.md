# For development

## Local installation

Install pypion from a local checkout into a virtual environment (in
editable mode, so changes to the source are used without reinstalling):

```
python3 -m venv ~/.local/venv
source ~/.local/venv/bin/activate
git clone git@github.com:greensh16/PyPion.git
cd PyPion/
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

Releases are uploaded to https://pypi.org/project/pypion/ by the
GitHub Actions workflow `.github/workflows/python-publish.yml`, using PyPI
trusted publishing (no passwords or API tokens).

One-time setup: an owner of the pypion project on PyPI adds a GitHub
publisher under the project's settings -> Publishing,
https://pypi.org/manage/project/pypion/settings/publishing/, with owner
`greensh16`, repository `PyPion`, workflow `python-publish.yml` and
environment `pypi`.  GitHub creates the environment `pypi` in the repository
the first time the workflow uses it; a repository admin can add required
reviewers to it (Settings -> Environments), so that each upload has to be
approved.

To check that the package builds on GitHub without releasing it, start
the workflow by hand: Actions -> Upload Python Package -> Run workflow
(it builds and checks, and uploads only for a release).

To make a release:

1. Increase `version` in `pyproject.toml` (PyPI does not accept the same
   version twice), and merge to `master`.
2. On GitHub, create a release with a new tag `v<version>`, e.g. `v2.1.0`.
   Publishing the release starts the workflow, which checks that the tag
   matches the version, builds the package and uploads it to PyPI.

Versions 2.0.0 and 2.0.1 were released as `pion-reader` (module
`pion_reader`) from the fork https://github.com/jmackey-astro/PyPion-dev.
Its last version, 2.0.2, depends on pypion and contains only a module
`pion_reader` that imports `pion_reader.X` as `pypion.X`.  pypion itself
must not contain `pion_reader`: pip would delete it when it upgrades
pion-reader 2.0.1 to 2.0.2.
