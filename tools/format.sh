#!/usr/bin/env bash
#
# Format all Python files of PyPion with yapf (default pep8 style, as in
# NEMO).  Run before committing:  tools/format.sh
#
set -o errexit
script_dir="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
cd "${script_dir}/.."
yapf=$(command -v yapf3 || command -v yapf || true)
if [[ -z ${yapf} ]]; then
  echo "yapf not found: install it with 'pip install yapf' (or apt install yapf3)"
  exit 1
fi
${yapf} --version
${yapf} -ir src tests examples
