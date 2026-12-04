//! Build and query offline boundary packs.
#![forbid(unsafe_code)]
use rs_boundaries::Boundaries;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice(){
 [cmd,path,lat,lon] if cmd=="lookup"=>{
 let db=Boundaries::open(path)?;
 for id in db.ids(lat.to_str().ok_or("invalid latitude")?.parse()?,lon.to_str().ok_or("invalid longitude")?.parse()?)?{println!("{id}")}
 }
 [cmd,path] if cmd=="info"=>{
 let db=Boundaries::open(path)?;let(w,h)=db.dimensions();println!("{w}x{h} grid, {} IDs",db.area_ids().len());
 }
 #[cfg(feature="build")]
 [cmd,input,output] if cmd=="build"=>{
 use std::{fs::File,io::Write};
 let pack=rs_boundaries::builder::from_reader(File::open(input)?)?;
 let mut f=File::create_new(output)?;f.write_all(&pack)?;f.sync_all()?;
 println!("Wrote {} bytes",pack.len());
 }
 _=>return Err("usage: boundaries lookup PACK LAT LON | info PACK | build INPUT.ser NEW.bin (requires build feature)".into())
 }
    Ok(())
}
