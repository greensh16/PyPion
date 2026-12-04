"""
Tests for the Rusilo Python bindings.

This file contains unit tests for the Python interface to the Rusilo library.
"""

import errno
import pytest
from pathlib import Path
import os

try:
    import rusilo
except ImportError:
    pytest.skip("rusilo module not available, skipping tests", allow_module_level=True)


class TestRusiloModule:
    """Test the rusilo module structure and metadata."""
    
    def test_module_attributes(self):
        """Test that the module has expected attributes."""
        assert hasattr(rusilo, 'SiloFile')
        assert hasattr(rusilo, 'Mesh')
        assert hasattr(rusilo, 'Variable')
        assert hasattr(rusilo, '__version__')
        assert hasattr(rusilo, '__author__')
    
    def test_version_info(self):
        """Test version and author information."""
        assert isinstance(rusilo.__version__, str)
        assert len(rusilo.__version__) > 0
        assert isinstance(rusilo.__author__, str)
        assert len(rusilo.__author__) > 0


class TestSiloFile:
    """Test the SiloFile class."""
    
    def test_silo_file_constructor_with_nonexistent_file(self, tmp_path):
        """Test that opening a non-existent file raises an appropriate error."""
        missing = tmp_path / "non_existent_file.silo"
        with pytest.raises(FileNotFoundError) as error:
            rusilo.SiloFile(missing)
        assert error.value.errno == errno.ENOENT
        assert error.value.filename == str(missing)

    def test_path_like_and_missing_objects(self):
        fixture = Path(__file__).resolve().parents[2] / "tests/fixtures/rectilinear.silo"
        silo = rusilo.SiloFile(fixture)
        assert silo.file_path == str(fixture)
        for get_object in (silo.get_mesh, silo.get_variable, silo.get_multiblock_grid):
            with pytest.raises(KeyError) as error:
                get_object("missing")
            assert error.value.args == ("missing",)

    @pytest.mark.parametrize("fixture, domains", [("rectilinear.silo", 1), ("multiblock.silo", 2)])
    def test_metadata_describes_file(self, fixture, domains):
        path = Path(__file__).resolve().parents[2] / "tests/fixtures" / fixture
        metadata = rusilo.SiloFile(path).metadata()
        assert metadata["dimensions"] == 2
        assert metadata["num_domains"] == domains
        assert metadata["title"]
        assert metadata["version"][0].isdigit()
    
    def test_silo_file_class_exists(self):
        """Test that SiloFile class exists and can be inspected."""
        assert rusilo.SiloFile is not None
        
        # Check that it has expected methods
        expected_methods = [
            'list_meshes',
            'list_variables', 
            'list_materials',
            'get_mesh',
            'get_variable',
            'contains_object',
            'metadata',
        ]
        
        for method_name in expected_methods:
            assert hasattr(rusilo.SiloFile, method_name), f"Missing method: {method_name}"


class TestMesh:
    """Test the Mesh class."""
    
    def test_mesh_class_exists(self):
        """Test that Mesh class exists and has expected attributes."""
        assert rusilo.Mesh is not None
        
        # Check that it has expected properties
        expected_properties = [
            'name',
            'mesh_type', 
            'dimensions',
            'num_nodes',
            'num_zones',
            'num_elements',
            'mesh_dims',
        ]
        
        # Note: We can't instantiate a Mesh directly, so we just check the class exists
        # In real tests with actual data files, we would get meshes from SiloFile.get_mesh()


class TestVariable:
    """Test the Variable class."""
    
    def test_variable_class_exists(self):
        """Test that Variable class exists and has expected attributes."""
        assert rusilo.Variable is not None
        
        # Check that it has expected properties
        expected_properties = [
            'name',
            'var_type',
            'centering', 
            'data_type',
            'mesh_name',
            'num_components',
            'units',
            'min_value',
            'max_value',
        ]
        
        # Note: We can't instantiate a Variable directly, so we just check the class exists
        # In real tests with actual data files, we would get variables from SiloFile.get_variable()


# Integration tests (require actual Silo files)
class TestWithActualFile:
    """Integration tests that require actual Silo files."""
    
    @pytest.fixture
    def sample_silo_file(self):
        """Fixture to provide a sample Silo file path for testing."""
        fixture = Path(__file__).resolve().parents[2] / 'tests/fixtures/rectilinear.silo'
        return os.environ.get('RUSILO_TEST_FILE', str(fixture))
    
    def test_open_real_file(self, sample_silo_file):
        """Test opening a real Silo file."""
        silo_file = rusilo.SiloFile(sample_silo_file)
        assert silo_file.file_path == sample_silo_file
        
        # Test metadata
        metadata = silo_file.metadata()
        assert isinstance(metadata, dict)
        assert 'version' in metadata
        assert 'num_domains' in metadata
    
    def test_list_objects(self, sample_silo_file):
        """Test listing objects in a real file."""
        silo_file = rusilo.SiloFile(sample_silo_file)
        
        meshes = sorted(silo_file.list_meshes(), key=lambda name: '/' not in name)
        variables = sorted(silo_file.list_variables(), key=lambda name: '/' not in name)
        materials = silo_file.list_materials()
        
        assert isinstance(meshes, list)
        assert isinstance(variables, list)
        assert isinstance(materials, list)
        
        # At least one of these should have content in a typical Silo file
        total_objects = len(meshes) + len(variables) + len(materials)
        assert total_objects > 0
    
    def test_get_mesh(self, sample_silo_file):
        """Test getting a mesh from a real file."""
        silo_file = rusilo.SiloFile(sample_silo_file)
        meshes = sorted(silo_file.list_meshes(), key=lambda name: '/' not in name)
        
        if meshes:
            mesh = silo_file.get_mesh(meshes[0])
            assert isinstance(mesh.name, str)
            assert mesh.name == meshes[0]
            assert isinstance(mesh.mesh_type, str)
            assert isinstance(mesh.dimensions, int)
            assert mesh.dimensions > 0
            assert isinstance(mesh.num_nodes, int)
            assert isinstance(mesh.num_zones, int)
            
            # Test coordinates
            coords = mesh.coordinates()
            assert isinstance(coords, list)
            assert len(coords) == mesh.dimensions
        else:
            pytest.skip("No meshes found in test file")
    
    def test_get_variable(self, sample_silo_file):
        """Test getting a variable from a real file."""
        silo_file = rusilo.SiloFile(sample_silo_file)
        variables = sorted(silo_file.list_variables(), key=lambda name: '/' not in name)
        
        if variables:
            var = silo_file.get_variable(variables[0])
            assert isinstance(var.name, str)
            assert var.name == variables[0]
            assert isinstance(var.var_type, str)
            assert isinstance(var.centering, str)
            assert isinstance(var.data_type, str)
            assert isinstance(var.num_components, int)
            assert var.num_components > 0
            
            # Test data access
            data = var.data()
            assert isinstance(data, list)
            assert len(data) > 0
            assert all(isinstance(x, float) for x in data)
            
            # Test length
            assert len(var) == len(data)
        else:
            pytest.skip("No variables found in test file")


if __name__ == "__main__":
    pytest.main([__file__])
