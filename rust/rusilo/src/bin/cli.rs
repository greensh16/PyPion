use rusilo::SiloFile;
use std::env;
use std::process;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!("Usage: {} <silo-file>", args[0]);
        process::exit(1);
    }

    let filename = &args[1];

    println!("Rusilo CLI - Silo File Reader");
    println!("Opening file: {}", filename);

    match SiloFile::open(filename) {
        Ok(silo_file) => {
            println!("Successfully opened Silo file");
            println!("File info: {:?}", silo_file.metadata());

            // Demo: list available meshes
            let meshes = silo_file.list_meshes();
            if !meshes.is_empty() {
                println!("Available meshes:");
                for mesh_name in meshes {
                    println!("  - {}", mesh_name);
                }
            }

            // Demo: list available variables
            let variables = silo_file.list_variables();
            if !variables.is_empty() {
                println!("Available variables:");
                for var_name in variables {
                    println!("  - {}", var_name);
                }
            }
        }
        Err(e) => {
            eprintln!("Error opening Silo file: {}", e);
            process::exit(1);
        }
    }
}
