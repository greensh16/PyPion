use rusilo::{SiloError, SiloFile, SiloResult};
use std::io::Write;
use tempfile::NamedTempFile;

#[test]
fn rejects_a_truncated_pdb_header() -> SiloResult<()> {
    let mut file = NamedTempFile::new()?;
    file.write_all(b"!<<PDB:II>>!")?;
    assert!(matches!(
        SiloFile::open(file.path()),
        Err(SiloError::InvalidFormat(_))
    ));
    Ok(())
}

#[test]
fn rejects_a_zero_filled_file_with_the_pdb_signature() -> SiloResult<()> {
    let mut file = NamedTempFile::new()?;
    file.write_all(b"!<<PDB:II>>!\n")?;
    file.write_all(&[0; 4096])?;
    assert!(SiloFile::open(file.path()).is_err());
    Ok(())
}
