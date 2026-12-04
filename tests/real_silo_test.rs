use rusilo::objects::mesh::MeshType;
use rusilo::objects::var::{DataType, VariableCentering};
use rusilo::{SiloError, SiloFile, SiloResult};

const FIXTURE: &str = "tests/fixtures/rectilinear.silo";

#[test]
fn reads_catalog_and_mesh_written_by_libsilo() -> SiloResult<()> {
    let file = SiloFile::open(FIXTURE)?;
    assert_eq!(file.list_meshes(), ["grid"]);
    assert_eq!(file.list_variables(), ["pressure", "temperature"]);
    assert!(file.list_materials().is_empty());

    let mesh = file.get_mesh("/grid")?;
    assert_eq!(mesh.mesh_type(), &MeshType::Rectilinear);
    assert_eq!(mesh.mesh_dims(), Some([4, 3, 1]));
    assert_eq!(mesh.num_nodes(), 12);
    assert_eq!(mesh.num_zones(), 6);
    assert_eq!(
        mesh.coordinates(),
        &[vec![10.0, 20.0, 40.0, 80.0], vec![100.0, 110.0, 120.0]]
    );
    mesh.validate()
}

#[test]
fn reads_the_requested_field_using_its_type_and_storage_order() -> SiloResult<()> {
    let file = SiloFile::open(FIXTURE)?;
    let temperature = file.get_variable("temperature")?;
    assert_eq!(temperature.mesh_name(), "grid");
    assert_eq!(temperature.centering(), &VariableCentering::Zone);
    assert_eq!(temperature.data_type(), &DataType::Float32);
    assert_eq!(temperature.units(), Some("K"));
    assert_eq!(temperature.as_f64(), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);

    let pressure = file.get_variable("pressure")?;
    assert_eq!(pressure.data_type(), &DataType::Float64);
    assert_eq!(pressure.as_f64(), [80.0, 81.0, 82.0, 90.0, 91.0, 92.0]);
    assert!(matches!(
        file.get_variable("missing"),
        Err(SiloError::ObjectNotFound(_))
    ));
    Ok(())
}

#[cfg(feature = "ffi")]
#[test]
fn ffi_reads_the_same_objects_and_values() -> SiloResult<()> {
    let native = rusilo::FfiBackedSiloFile::open(FIXTURE)?;
    let rust = SiloFile::open(FIXTURE)?;
    assert_eq!(native.list_meshes(), rust.list_meshes());
    let native_variables = native.list_variables();
    assert!(
        rust.list_variables()
            .iter()
            .all(|name| native_variables.contains(name))
    );
    assert_eq!(
        native.get_mesh("grid")?.coordinates(),
        rust.get_mesh("grid")?.coordinates()
    );
    for name in rust.list_variables() {
        let native = native.get_variable(&name)?;
        let rust = rust.get_variable(&name)?;
        assert_eq!(native.as_f64(), rust.as_f64());
        assert_eq!(native.units(), rust.units());
        assert_eq!(native.centering(), rust.centering());
    }
    Ok(())
}

const MULTIBLOCK_FIXTURE: &str = "tests/fixtures/multiblock.silo";

#[test]
fn assembles_multiblock_fields_by_coordinates() -> SiloResult<()> {
    let silo = SiloFile::open(MULTIBLOCK_FIXTURE)?;
    assert_eq!(
        silo.list_multiblock_variables(),
        ["Incomplete", "Nodes", "Temperature"]
    );

    // The variable lists the right block first. That block has descending x
    // coordinates. Both blocks contain one ghost sample at each x boundary.
    let grid = silo.get_multiblock_grid("/Temperature")?;
    assert_eq!(grid.name, "Temperature");
    assert_eq!(grid.mesh_name.as_deref(), Some("Mesh"));
    assert_eq!(grid.centering, VariableCentering::Zone);
    assert_eq!(grid.units.as_deref(), Some("K"));
    assert_eq!(grid.shape, [1, 2, 4]);
    assert_eq!(
        grid.coordinates,
        [vec![0., 1., 3., 4., 6.], vec![10., 20., 40.], vec![]]
    );
    assert_eq!(grid.values, [11., 12., 13., 14., 21., 22., 23., 24.]);

    let nodes = silo.get_multiblock_grid("Nodes")?;
    assert_eq!(nodes.centering, VariableCentering::Node);
    assert_eq!(nodes.shape, [1, 3, 5]);
    assert_eq!(nodes.coordinates, grid.coordinates);
    assert_eq!(
        nodes.values,
        [
            10., 11., 12., 13., 14., 20., 21., 22., 23., 24., 30., 31., 32., 33., 34.,
        ]
    );
    Ok(())
}

#[test]
fn rejects_a_multivariable_missing_a_declared_mesh_block() -> SiloResult<()> {
    let silo = SiloFile::open(MULTIBLOCK_FIXTURE)?;
    assert!(matches!(
        silo.get_multiblock_grid("Incomplete"), Err(SiloError::InvalidFormat(message))
            if message.contains("does not cover its multimesh")
    ));
    Ok(())
}
