fn main() {
    // Nome e versão que o Windows mostra nas propriedades do arquivo.
    winresource::WindowsResource::new().set("ProductName", "Lince").set("FileDescription", "Agente do Lince").compile().expect("recursos do Windows");
}
