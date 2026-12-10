from .SiloHeader_data import OpenData
import os
import re
import warnings


def exit_with_error(message):
    """Stop with an error (raises RuntimeError)."""
    raise RuntimeError(message)


def warning(message):
    """Print a warning (Python's warnings module)."""
    warnings.warn(message, stacklevel=2)


def _snapshot_catalog(
    directory, filebase, *, start_seconds=None, finish_seconds=None, backend="silo"
):
    """Group primary files by timestep and validate selected snapshots."""
    filename = re.compile(
        re.escape(filebase)
        + r"(?:_level([0-9]+))?(?:_([0-9]{4,}))?\.([0-9]+)\.silo"
    )
    snapshots = {}
    with os.scandir(directory) as entries:
        for entry in entries:
            match = filename.fullmatch(entry.name)
            if match is None or not entry.is_file():
                continue
            level, group, timestep = match.groups()
            if int(group or 0) != 0:
                continue
            files = snapshots.setdefault(int(timestep), {})
            index = int(level or 0)
            if index in files:
                raise RuntimeError(f"Duplicate Silo file for level {index} at timestep {timestep}")
            files[index] = entry.path

    if not snapshots:
        exit_with_error(f"no '{filebase}' silo files found in '{directory}'")

    for timestep, files in sorted(snapshots.items()):
        levels = sorted(files)
        reader = OpenData(files[levels[0]], backend=backend)
        try:
            seconds = reader.sim_time().value
            count = int(reader.nlevels())
            expected = 1 if reader.format >= 2 else count
        finally:
            reader.close()
        if ((start_seconds is not None and seconds < start_seconds)
                or (finish_seconds is not None and seconds > finish_seconds)):
            continue
        if levels != list(range(expected)):
            raise RuntimeError(
                f"Incomplete Silo snapshot at timestep {timestep}: "
                f"expected file levels {list(range(expected))}, found {levels}"
            )
        yield [files[level] for level in levels], seconds, count


def batch_silos(dir,
                filebase,
                start_time=None,
                finish_time=None,
                time_unit=None,
                out_frequency=None,
                *,
                backend="silo"):
    """Return primary snapshot files in timestep order, grouped by refinement level.

    Bounds are inclusive and use `time_unit` ('sec', 'yr', or 'kyr').
    A format 2 snapshot has one primary file containing all levels. Companion
    files are resolved by the reader. Each expected primary file must be
    present for snapshots within the selected time range. Use
    backend="rusilo" to read PDB II headers without C Silo.
    """
    factor = {"kyr": 3.154e10, "yr": 3.154e7}.get(time_unit, 1)
    start_seconds = None if start_time is None else start_time * factor
    finish_seconds = None if finish_time is None else finish_time * factor
    catalog = list(_snapshot_catalog(
        dir, filebase, start_seconds=start_seconds, finish_seconds=finish_seconds,
        backend=backend,
    ))
    if not catalog:
        return []
    nested = any(count > 1 for _, _, count in catalog)
    if nested and finish_seconds is not None and finish_seconds > catalog[-1][1]:
        warning(
            f"specified finish time {float(finish_time):.3f} {time_unit} exceeds "
            f"the last selected snapshot time {catalog[-1][1] / factor:.3f} {time_unit}"
        )

    snapshots = [files for files, _, _ in catalog]
    if out_frequency is not None:
        if out_frequency < 1:
            raise ValueError("out_frequency must be positive")
        sampled = snapshots[::out_frequency]
        if nested and sampled[-1] is not snapshots[-1]:
            sampled.append(snapshots[-1])
        return sampled
    return snapshots
