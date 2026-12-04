use rusilo::{SiloError, SiloFile, SiloResult};
use std::path::PathBuf;

#[test]
#[ignore = "Requires the supplied BN_grad data"]
fn reads_a_bn_grad_domain_and_matches_libsilo() -> SiloResult<()> {
    let path = std::env::var_os("RUSILO_BN_GRAD_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| "BN_grad/BN_grad_level00_0000.00474000.silo".into());
    let file = SiloFile::open(&path)?;
    let name = "rank_0000_domain_0000/Temperature";
    assert!(file.list_variables().iter().any(|entry| entry == name));
    assert!(matches!(
        file.get_variable("Temperature"),
        Err(SiloError::Unsupported(_))
    ));
    let variable = file.get_variable(name)?;
    assert_eq!(variable.len(), 65_536);
    let mesh = file.get_mesh(variable.mesh_name())?;
    assert_eq!(mesh.mesh_dims(), Some([33, 33, 65]));
    mesh.validate()?;

    #[cfg(feature = "ffi")]
    {
        let native = rusilo::FfiBackedSiloFile::open(&path)?;
        assert_eq!(variable.as_f64(), native.get_variable(name)?.as_f64());
        assert_eq!(
            mesh.coordinates(),
            native.get_mesh(variable.mesh_name())?.coordinates()
        );
    }
    Ok(())
}
