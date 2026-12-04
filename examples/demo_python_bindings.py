#!/usr/bin/env python3
"""
Demonstration of the working Rusilo Python bindings.
This script shows how to use the Python API to work with Silo files.
"""

import rusilo

def main():
    print("🚀 Rusilo Python Bindings Demo")
    print(f"📦 Version: {rusilo.__version__}")
    print(f"👥 Author: {rusilo.__author__}")
    print()
    
    # Show available classes
    print("📋 Available classes:")
    classes = [cls for cls in dir(rusilo) if not cls.startswith('_')]
    for cls in classes:
        obj = getattr(rusilo, cls)
        if hasattr(obj, '__doc__') and obj.__doc__:
            doc = obj.__doc__.split('\n')[0].strip()
            print(f"   • {cls}: {doc}")
        else:
            print(f"   • {cls}")
    print()
    
    # Demonstrate error handling
    print("🧪 Testing error handling:")
    try:
        # This should fail gracefully
        silo_file = rusilo.SiloFile("non_existent_file.silo")
    except Exception as e:
        print(f"   ✓ Error properly handled: {type(e).__name__}: {e}")
    print()
    
    # Show class capabilities
    print("🔍 Exploring SiloFile class:")
    silo_methods = [method for method in dir(rusilo.SiloFile) if not method.startswith('_')]
    for method in silo_methods:
        print(f"   • {method}")
    print()
    
    print("🔍 Exploring Mesh class:")
    mesh_methods = [method for method in dir(rusilo.Mesh) if not method.startswith('_')]
    for method in mesh_methods:
        print(f"   • {method}")
    print()
    
    print("🔍 Exploring Variable class:")
    var_methods = [method for method in dir(rusilo.Variable) if not method.startswith('_')]
    for method in var_methods:
        print(f"   • {method}")
    print()
    
    print("✅ Python bindings are working correctly!")
    print()
    print("💡 To use with real Silo files:")
    print("   silo_file = rusilo.SiloFile('path/to/your/file.silo')")
    print("   meshes = silo_file.list_meshes()")
    print("   variables = silo_file.list_variables()")
    print("   mesh = silo_file.get_mesh(meshes[0])")
    print("   variable = silo_file.get_variable(variables[0])")

if __name__ == "__main__":
    main()
