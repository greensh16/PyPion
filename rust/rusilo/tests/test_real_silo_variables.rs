use byteorder::{BigEndian, ByteOrder, LittleEndian, WriteBytesExt};
use rusilo::{SiloFile, SiloObjectType, SiloResult};
use std::io::Write;
use tempfile::NamedTempFile;

fn synthetic_variable<B: ByteOrder>(big_endian: bool) -> SiloResult<()> {
    let mut payload = Vec::new();
    for value in [2, 1, 2, 2, 1, 3, 4] {
        payload.write_i32::<B>(value)?;
    }
    payload.write_all(b"grid")?;
    for value in [1.25, 2.5, 5.0, 10.0] {
        payload.write_f64::<B>(value)?;
    }

    let name = b"density";
    let mut table = Vec::new();
    table.write_u32::<B>(name.len() as u32)?;
    table.write_all(name)?;
    table.write_u32::<B>(SiloObjectType::DBQuadVar as u32)?;
    table.write_u64::<B>(payload.len() as u64)?;
    table.write_u64::<B>(0)?;
    table.write_u32::<B>(0)?;
    table.write_u32::<B>(0)?;

    let mut file = NamedTempFile::new()?;
    file.write_u32::<B>(0x21424450)?;
    file.write_u32::<B>(1)?;
    file.write_u32::<B>(u32::from(big_endian))?;
    file.write_u32::<B>(1)?;
    file.write_u64::<B>(48)?;
    file.write_u64::<B>(table.len() as u64)?;
    let data_offset = 48 + table.len() as u64;
    file.write_u64::<B>(data_offset)?;
    file.write_u64::<B>(data_offset + payload.len() as u64)?;
    file.write_all(&table)?;
    file.write_all(&payload)?;

    let silo = SiloFile::open(file.path())?;
    assert!(silo.list_meshes().is_empty());
    assert!(silo.list_materials().is_empty());
    assert_eq!(silo.list_variables(), ["density"]);
    let density = silo.get_variable("density")?;
    assert_eq!(density.mesh_name(), "grid");
    assert_eq!(density.as_f64(), [1.25, 2.5, 5.0, 10.0]);
    Ok(())
}

#[test]
fn synthetic_catalog_and_getters_agree_in_both_byte_orders() -> SiloResult<()> {
    synthetic_variable::<LittleEndian>(false)?;
    synthetic_variable::<BigEndian>(true)
}
