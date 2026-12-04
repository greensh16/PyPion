#!/usr/bin/env python3
"""
Plot temperature slice from Silo file

This script extracts temperature data from a Silo file using the rusilo Python bindings
and creates a 2D slice visualization using matplotlib.
"""

import argparse
import sys
from pathlib import Path
import numpy as np
import matplotlib
# Use non-interactive backend to avoid GUI issues
matplotlib.use('Agg')
import matplotlib.pyplot as plt
from matplotlib.colors import LogNorm, Normalize

def setup_arguments():
    """Set up command line arguments."""
    parser = argparse.ArgumentParser(
        description="Extract and plot temperature slice from Silo file",
        formatter_class=argparse.ArgumentDefaultsHelpFormatter
    )
    
    source = parser.add_mutually_exclusive_group()
    source.add_argument(
        '--file', '-f',
        default='BN_grad/BN_grad_level00_0000.00474000.silo',
        help='Path to the Silo file'
    )
    source.add_argument(
        "--levels", nargs="+", metavar="FILE",
        help="Refinement files, ordered coarse to fine",
    )
    parser.add_argument("--axis", choices=("x", "y", "z"), default="z")
    
    parser.add_argument(
        '--variable', '-v',
        default='Temperature',
        help='Name of the variable to plot'
    )
    
    position = parser.add_mutually_exclusive_group()
    position.add_argument(
        '--slice-index', '-s',
        type=int,
        default=None,
        help='Index on the selected axis (default: middle slice)'
    )
    position.add_argument("--coordinate", type=float, help="Slice position in file coordinates")
    
    parser.add_argument(
        '--output', '-o',
        default='slices/temperature_slice.png',
        help='Output PNG file path'
    )
    
    parser.add_argument(
        '--colormap',
        default='inferno',
        help='Matplotlib colormap name'
    )
    parser.add_argument(
        "--log",
        action="store_true",
        help="Use a logarithmic scale (full field range for a single file)",
    )
    parser.add_argument(
        "--limits", nargs=2, type=float, metavar=("MIN", "MAX"),
        help="Set the color range and read only the selected plane",
    )
    
    parser.add_argument(
        '--dpi',
        type=int,
        default=300,
        help='Output image DPI'
    )
    
    parser.add_argument(
        '--verbose', '-V',
        action='store_true',
        help='Enable verbose output'
    )
    
    args = parser.parse_args()
    if args.levels and args.slice_index is not None:
        parser.error("--levels takes a physical --coordinate")
    return args

def log(message, verbose=True):
    """Print log message if verbose mode is enabled."""
    if verbose:
        print(f"[INFO] {message}")

def load_silo_data(file_path, variable_name, verbose=False):
    """Load a single-block or assembled multiblock field for plotting."""
    import rusilo

    log(f"Loading Silo file: {file_path}", verbose)
    silo = rusilo.SiloFile(file_path)
    if variable_name.lstrip("/") in silo.list_multiblock_variables():
        grid = silo.get_multiblock_grid(variable_name)
        log(f"Assembled {grid.name}: {grid.shape} (z, y, x)", verbose)
        return grid, grid.asarray(), tuple(reversed(grid.shape)), grid.coordinates()

    variable = silo.get_variable(variable_name)
    mesh = silo.get_mesh(variable.mesh_name)
    values, dimensions = process_data(variable, mesh, verbose)
    coordinates = None
    if mesh.mesh_type == "rectilinear":
        bounds = variable.active_bounds or tuple((0, size) for size in values.shape)
        extra = int(variable.centering == "zone")
        axes = [axis[start:stop + extra]
                for axis, (start, stop) in zip(mesh.coordinates(), reversed(bounds))]
        coordinates = tuple(axes + [[] for _ in range(3 - len(axes))])
    return variable, values, dimensions, coordinates


def process_data(variable, mesh, verbose=False):
    """Reshape a scalar field using its associated mesh and centering."""
    if mesh.mesh_dims is None:
        raise ValueError("A structured mesh with dimensions is required")
    if variable.num_components != 1:
        raise ValueError("Select a scalar variable to plot")

    dims = tuple(mesh.mesh_dims)
    if variable.centering == "zone":
        dims = tuple(
            size - 1 if axis < mesh.dimensions else 1
            for axis, size in enumerate(dims)
        )
    elif variable.centering != "node":
        raise ValueError(f"Unsupported variable centering: {variable.centering}")

    nx, ny, nz = dims
    if min(dims) <= 0:
        raise ValueError(f"Invalid grid dimensions: {dims}")

    expected_shape = (nz, ny, nx)
    if variable.grid_shape is not None and variable.grid_shape != expected_shape:
        raise ValueError(
            f"Stored field shape {variable.grid_shape} disagrees with mesh shape {expected_shape}"
        )

    data = variable.asarray()
    expected = nx * ny * nz
    if data.size != expected:
        raise ValueError(
            f"Grid {dims} requires {expected} values, but the variable has {data.size}"
        )

    values = data.reshape(expected_shape)
    if variable.active_bounds is not None:
        values = values[tuple(slice(start, stop) for start, stop in variable.active_bounds)]
    dims = tuple(reversed(values.shape))
    log(f"Loaded active field grid {dims} (x, y, z)", verbose)
    return values, dims


def create_slice_plot(
    temp_3d, dimensions, slice_index, output_path, colormap, dpi, verbose=False,
    *, field_name="Temperature", units=None, coordinates=None, centering="node",
    log_scale=False, axis="z", limits=None, selected_plane=False,
):
    """Create and save the 2D slice plot."""
    if temp_3d.shape != tuple(reversed(dimensions)):
        raise ValueError("The field shape disagrees with the supplied grid dimensions")
    
    axis_index = "xyz".index(axis)
    array_axis = 2 - axis_index
    axis_size = temp_3d.shape[array_axis]
    if selected_plane:
        data_index = 0
    else:
        data_index = slice_index if slice_index is not None else axis_size // 2
        slice_index = data_index
    if data_index < 0 or data_index >= axis_size:
        raise ValueError(f"Slice index {data_index} out of range [0, {axis_size - 1}]")

    slice_2d = np.take(temp_3d, data_index, axis=array_axis)
    minimum, maximum = np.min(slice_2d), np.max(slice_2d)
    log(f"Slice dimensions: {slice_2d.shape}", verbose)
    log(f"Slice data range: [{minimum:.4g}, {maximum:.4g}]", verbose)
    norm = None
    if log_scale or limits is not None:
        lower, upper = limits if limits is not None else (np.min(temp_3d), np.max(temp_3d))
        if not (-np.inf < lower <= upper < np.inf):
            raise ValueError("Color limits must be finite and ordered")
        if log_scale and lower <= 0:
            raise ValueError("Logarithmic plotting requires positive color limits")
        norm = (LogNorm if log_scale else Normalize)(vmin=lower, vmax=upper)
    
    x = np.arange(slice_2d.shape[1])
    y = np.arange(slice_2d.shape[0])
    horizontal, vertical = (i for i in range(3) if i != axis_index)
    x_axis, y_axis = "xyz"[horizontal].upper(), "xyz"[vertical].upper()
    x_label, y_label = f"{x_axis} index", f"{y_axis} index"
    shading = "nearest"
    position = ""
    if coordinates is not None:
        x_nodes, y_nodes = coordinates[horizontal], coordinates[vertical]
        slice_nodes = coordinates[axis_index]
        if x_nodes and y_nodes:
            x, y = x_nodes, y_nodes
            x_label, y_label = f"{x_axis} (file coordinates)", f"{y_axis} (file coordinates)"
            shading = "flat" if centering == "zone" else "nearest"
        if slice_nodes:
            value = slice_nodes[data_index]
            if centering == "zone":
                value = (value + slice_nodes[data_index + 1]) / 2
            position = f" at {axis} = {value:.4g}"

    # Create the plot
    log(f"Creating plot with colormap '{colormap}'", verbose)
    fig, ax = plt.subplots(figsize=(10, 8))
    
    try:
        c = ax.pcolormesh(x, y, slice_2d, cmap=colormap, shading=shading, norm=norm)
        
        # Add colorbar
        cbar = fig.colorbar(c, ax=ax)
        label = f"{field_name} ({units})" if units else field_name
        cbar.set_label(f"{label} · log scale" if log_scale else label, fontsize=12)
        
        # Set labels and title
        ax.set_xlabel(x_label, fontsize=12)
        ax.set_ylabel(y_label, fontsize=12)
        label = "" if slice_index is None else f" {slice_index}"
        ax.set_title(f'{field_name} {axis.upper()}-slice{label}{position}\nRange [{minimum:.4g}, {maximum:.4g}]',
                    fontsize=14, pad=20)
        
        # Make the plot look nice
        ax.set_aspect('equal')
        plt.tight_layout()
        
        # Save the plot
        log(f"Saving plot to: {output_path} (DPI: {dpi})", verbose)
        path = Path(output_path)
        path.parent.mkdir(parents=True, exist_ok=True)
        fig.savefig(path, dpi=dpi, bbox_inches='tight')
        plt.close(fig)
        
        log(f"✅ Plot saved successfully!", verbose)
        
    except Exception as e:
        plt.close(fig)
        print(f"❌ Failed to create plot: {e}")
        sys.exit(1)


def plot_levels(args):
    from rusilo import read_refined_slice

    coordinate = 0.0 if args.coordinate is None else args.coordinate
    refined = read_refined_slice(args.levels, args.variable, axis=args.axis, coordinate=coordinate)
    log(f"Read {len(refined.tiles)} refinement planes", args.verbose)
    fig, ax = plt.subplots(figsize=(10, 8))
    try:
        image = refined.plot(ax, cmap=args.colormap, log=args.log, limits=args.limits)
        field = refined.tiles[0]
        name = field.name.rsplit("/", 1)[-1]
        label = f"{name} ({field.units})" if field.units else name
        fig.colorbar(image, ax=ax, label=label)
        ax.set_title(f"{name} at {args.axis} = {coordinate:.4g}")
        path = Path(args.output)
        path.parent.mkdir(parents=True, exist_ok=True)
        fig.savefig(path, dpi=args.dpi, bbox_inches="tight")
    finally:
        plt.close(fig)


def plot_file(args):
    from rusilo import SiloFile

    limits = args.limits
    selected_plane = not (args.log and limits is None and args.coordinate is None)
    if selected_plane:
        try:
            field = SiloFile(args.file).read_slice(
                args.variable, args.axis, index=args.slice_index, coordinate=args.coordinate,
            )
        except RuntimeError as error:
            if (args.coordinate is not None or args.axis != "z"
                    or not str(error).startswith("Unsupported feature: Non-rectilinear mesh")):
                raise
            selected_plane = False
        else:
            values = field.asarray()
            coordinates = field.coordinates()
            dimensions = tuple(reversed(field.shape))
            if args.log and limits is None:
                _, full, _, _ = load_silo_data(args.file, args.variable, args.verbose)
                limits = np.min(full), np.max(full)
    if not selected_plane:
        field, values, dimensions, coordinates = load_silo_data(args.file, args.variable, args.verbose)
    create_slice_plot(
        values, dimensions, args.slice_index,
        args.output, args.colormap, args.dpi, args.verbose,
        field_name=field.name.rsplit("/", 1)[-1], units=field.units,
        coordinates=coordinates, centering=field.centering, log_scale=args.log,
        axis=args.axis, limits=limits, selected_plane=selected_plane,
    )


def main():
    """Main function."""
    args = setup_arguments()
    
    try:
        if args.levels:
            plot_levels(args)
        else:
            plot_file(args)

        print(f"🎉 Successfully created temperature slice plot: {args.output}")
        
    except KeyboardInterrupt:
        print("\n⚠️ Interrupted by user")
        sys.exit(1)
    except Exception as e:
        print(f"❌ Unexpected error: {e}")
        if args.verbose:
            import traceback
            traceback.print_exc()
        sys.exit(1)

if __name__ == "__main__":
    main()
