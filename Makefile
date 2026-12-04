# Makefile for Rusilo project

.PHONY: help build test check clean python-dev python-build python-test python-install

# Default target
help:
	@echo "Available targets:"
	@echo "  build         - Build the Rust library"
	@echo "  test          - Run Rust tests"
	@echo "  check         - Check Rust code compilation"
	@echo "  clean         - Clean build artifacts"
	@echo ""
	@echo "  python-dev    - Build Python extension in development mode"
	@echo "  python-build  - Build Python wheel"
	@echo "  python-test   - Run Python tests"
	@echo "  python-install- Install Python package from wheel"
	@echo ""
	@echo "  example       - Run the example Python script"
	@echo "  all           - Build both Rust and Python components"

# Rust targets
build:
	cargo build --release

test:
	cargo test

check:
	cargo check
	cargo check --features ffi
	cargo check --features rusilo-py

clean:
	cargo clean
	rm -rf target/
	rm -rf python/build/
	rm -rf python/dist/
	rm -rf python/*.egg-info/
	find . -name "*.pyc" -delete
	find . -name "__pycache__" -type d -exec rm -rf {} + 2>/dev/null || true

# Python targets
python-dev:
	maturin develop --features rusilo-py

python-build:
	maturin build --features rusilo-py --release

python-test: python-dev
	pytest python/tests/

python-install:
	pip install target/wheels/*.whl

# Example targets
example: python-dev
	python examples/python_example.py

# Meta targets
all: build python-build

# Development setup
dev-setup:
	@echo "Setting up development environment..."
	pip install maturin pytest black isort mypy ruff
	rustup component add clippy rustfmt
	@echo "Development environment ready!"

# Formatting
format-rust:
	cargo fmt

format-python:
	black python/
	isort python/

format: format-rust format-python

# Linting
lint-rust:
	cargo clippy -- -D warnings

lint-python:
	ruff check python/

lint: lint-rust lint-python

# Full quality check
quality: format lint test python-test
	@echo "All quality checks passed!"
