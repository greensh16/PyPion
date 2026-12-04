#!/usr/bin/env python3
"""
Example usage of the Rusilo Python library.

This script demonstrates how to use the Rusilo Python bindings
to read and work with Silo files.
"""

import sys
import os

try:
    import rusilo
except ImportError:
    print("Error: rusilo package not found.")
    print("Make sure you have built and installed the Python extension:")
    print("  maturin develop --features rusilo-py")
    sys.exit(1)


def main():
    print(f"Rusilo Python bindings version: {rusilo.__version__}")
    print(f"Author: {rusilo.__author__}")
    print()

    example_file = sys.argv[1] if len(sys.argv) > 1 else "tests/fixtures/rectilinear.silo"

    print("Example usage:")
    print(f"# Open a Silo file")
    print(f"silo_file = rusilo.SiloFile('{example_file}')")
    print()
    
    print("# List available objects")
    print("meshes = silo_file.list_meshes()")
    print("variables = silo_file.list_variables()")
    print("materials = silo_file.list_materials()")
    print()
    
    print("# Get file metadata")
    print("metadata = silo_file.metadata()")
    print("print(f'File version: {metadata[\"version\"]}')")
    print("print(len(silo_file.list_all_objects()))")
    print()
    
    print("# Get a mesh")
    print("if meshes:")
    print("    mesh = silo_file.get_mesh(meshes[0])")
    print("    print(f'Mesh: {mesh}')")
    print("    print(f'  Type: {mesh.mesh_type}')")
    print("    print(f'  Dimensions: {mesh.dimensions}')")
    print("    print(f'  Nodes: {mesh.num_nodes}')")
    print("    print(f'  Zones: {mesh.num_zones}')")
    print("    ")
    print("    # Get mesh coordinates")
    print("    coords = mesh.coordinates()")
    print("    print(f'  Coordinate arrays: {len(coords)}')")
    print()
    
    print("# Get a variable")
    print("if variables:")
    print("    var = silo_file.get_variable(variables[0])")
    print("    print(f'Variable: {var}')")
    print("    print(f'  Type: {var.var_type}')")
    print("    print(f'  Centering: {var.centering}')")
    print("    print(f'  Data type: {var.data_type}')")
    print("    print(f'  Length: {len(var)}')")
    print("    print(f'  Components: {var.num_components}')")
    print("    ")
    print("    if var.units:")
    print("        print(f'  Units: {var.units}')")
    print("    if var.min_value is not None:")
    print("        print(f'  Range: {var.min_value} to {var.max_value}')")
    print("    ")
    print("    # Get variable data")
    print("    data = var.data()")
    print("    print(f'  First few values: {data[:5]}')")
    print()
    
    if not os.path.exists(example_file):
        sys.exit(f"File not found: {example_file}")
    demonstrate_with_file(example_file)


def demonstrate_with_file(file_path):
    """Actually demonstrate the API with a real file."""
    print("\n" + "="*50)
    print("REAL FILE DEMONSTRATION")
    print("="*50)
    
    # Open the file
    silo_file = rusilo.SiloFile(file_path)
    print(f"Opened: {silo_file}")
    
    # Get metadata
    metadata = silo_file.metadata()
    print(f"Metadata: {metadata}")
    
    # List objects
    meshes = silo_file.list_meshes()
    variables = silo_file.list_variables()
    materials = silo_file.list_materials()
    
    print(f"Found {len(meshes)} meshes: {meshes}")
    print(f"Found {len(variables)} variables: {variables}")
    print(f"Found {len(materials)} materials: {materials}")
    
    # Examine first mesh if available
    if meshes:
        mesh = silo_file.get_mesh(meshes[0])
        print(f"\nMesh '{mesh.name}':")
        print(f"  Type: {mesh.mesh_type}")
        print(f"  Dimensions: {mesh.dimensions}")
        print(f"  Nodes: {mesh.num_nodes}")
        print(f"  Zones: {mesh.num_zones}")
        
        coords = mesh.coordinates()
        print(f"  Coordinate arrays: {len(coords)}")
        
        if mesh.mesh_dims:
            print(f"  Mesh dimensions: {mesh.mesh_dims}")
    
    # Examine first variable if available
    if variables:
        var = silo_file.get_variable(variables[0])
        print(f"\nVariable '{var.name}':")
        print(f"  Type: {var.var_type}")
        print(f"  Centering: {var.centering}")
        print(f"  Data type: {var.data_type}")
        print(f"  Length: {len(var)}")
        print(f"  Components: {var.num_components}")
        
        if var.units:
            print(f"  Units: {var.units}")
        if var.min_value is not None:
            print(f"  Range: {var.min_value} to {var.max_value}")
        
        data = var.data()
        print(f"  First few values: {data[:min(5, len(data))]}")


if __name__ == "__main__":
    main()
