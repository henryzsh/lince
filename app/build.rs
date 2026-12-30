fn main() {
    println!("cargo:rerun-if-changed=icons/lince.ico");
    // Ícone, nome e versão que o Windows mostra nas propriedades do arquivo.
    winresource::WindowsResource::new().set_icon("icons/lince.ico").set("ProductName", "Lince").set("FileDescription", "Lince").compile().expect("recursos do Windows");
}
