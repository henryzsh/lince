//! "Como resolver": os passos de cada problema que as regras reconhecem, do mais fácil ao que resolve de vez.
use crate::processos::Item;
use lince_central::regras::Problema;

/// O que um botão de passo pode fazer. É uma lista fechada: nenhuma regra manda rodar um comando.
#[derive(Clone, PartialEq, Debug)]
pub enum Faz {
    /// Abre o painel do programa já com a pergunta "Fechar?".
    Fechar(String),
    /// Uma tela das Configurações do Windows, no endereço `ms-settings:`.
    Configuracoes(&'static str),
    /// A tela que diz quem abre com o PC.
    Inicializacao,
    CopiarRecado,
}

pub struct Passo { pub titulo: String, pub porque: String, pub botao: Option<(&'static str, Faz)> }

fn passo(titulo: impl Into<String>, porque: impl Into<String>, botao: Option<(&'static str, Faz)>) -> Passo {
    Passo { titulo: titulo.into(), porque: porque.into(), botao }
}

/// `itens` são os programas abertos agora. Vazio: a regra não tem passos próprios, e vale o "O que fazer" dela.
pub fn solucoes(p: &Problema, itens: &[Item]) -> Vec<Passo> {
    let recado = || Some(("Copiar recado", Faz::CopiarRecado));
    let abre = |t| Some(("Abrir", Faz::Configuracoes(t)));
    let menos = || passo("Deixar menos programas abrindo com o PC", "O que não abre sozinho não ocupa o PC.", Some(("Escolher", Faz::Inicializacao)));
    let maior = |uso: fn(&Item) -> f64, porque: &str| {
        itens.iter().filter(|x| x.deixe_aberto().is_none()).max_by(|a, b| uso(a).total_cmp(&uso(b))).map(|x| passo(format!("Fechar: {}", x.nome), porque, Some(("Fechar", Faz::Fechar(x.chave.clone())))))
    };
    let mais_memoria = || maior(|x| x.uso.mem_mb, "É o que mais ocupa a memória agora.");
    let espaco = || vec![
        passo("Apagar o que o Windows não usa mais", "Temporários e Lixeira. Seus documentos ficam como estão.", abre("storagesense")),
        passo("Limpar a pasta Downloads", "Apague só o que você sabe que não precisa.", None),
    ];
    let nome = &p.alvo;
    match p.regra.as_str() {
        "falta-memoria" => mais_memoria().into_iter().chain([menos(), passo("Pôr mais memória", "Só isto resolve de vez. Precisa do técnico.", recado())]).collect(),
        "memoria-no-limite" | "memoria-esgotou" => mais_memoria().into_iter().chain([menos()]).collect(),
        "muita-coisa-ao-ligar" => vec![menos()],
        "pouco-espaco" | "disco-quase-cheio" | "espaco-diminuindo" => espaco(),
        "hd-lento" | "hd-antigo" => vec![menos(), passo("Trocar o disco por um SSD", "Só isto resolve de vez. Dá para manter seus arquivos.", recado())],
        // Nada de reparo automático: num disco com defeito, pode piorar.
        "disco-com-defeito" | "erros-de-disco" | "disco-gasto" => vec![
            passo("Copiar os arquivos importantes", "Para um pendrive, outro PC ou a nuvem. Faça isto primeiro.", None),
            passo("Chamar o técnico para ver o disco", "O Lince não conserta peça.", recado()),
        ],
        "tela-azul" | "video-reiniciou" => vec![
            passo("Procurar atualizações do Windows", "Elas trazem correções e programas das peças.", abre("windowsupdate")),
            passo("Atualizar o programa da placa pelo fabricante", "Precisa do técnico.", recado()),
        ],
        "processador-no-limite" => maior(|x| x.uso.cpu, "É o que mais usa o processador agora. Feche só se você o conhece.").into_iter().chain([passo("Avisar o técnico", "Ele vê se o programa tem defeito ou se o PC é fraco para ele.", recado())]).collect(),
        "programa-trava" | "programa-trava-sem-medicao" => vec![
            passo(format!("Atualizar: {nome}"), "As atualizações corrigem travamentos. Costuma ficar no menu Ajuda, Sobre ou Conta do programa.", None),
            passo("Reparar ou instalar de novo", format!("Se ainda travar. Na lista do Windows, procure: {nome}."), abre("appsfeatures")),
        ],
        "programa-trava-por-memoria" => vec![
            passo("Resolver a falta de memória", format!("É ela que derruba o programa. Instalar de novo não adianta: {nome}."), None),
            passo("Fechar o que não usa antes de abrir", "Deixa espaço para ele trabalhar.", None),
        ],
        "sem-reiniciar" => vec![passo("Reiniciar o PC", "Salve tudo e escolha Reiniciar no menu Iniciar. Desligar não tem o mesmo efeito.", None)],
        _ => vec![],
    }
}

#[cfg(test)]
mod testes {
    use super::{solucoes, Faz};
    use crate::processos::{Consumo, Grupo, Item};
    use lince_central::regras::{Confianca, Nivel, Problema, Quando};

    fn item(exe: &str, mem_mb: f64, grupo: Grupo) -> Item {
        Item { chave: exe.into(), nome: exe.into(), nome_nas_falhas: exe.into(), exe: exe.into(), editora: None, icone: None, grupo, ids: vec![], partes: vec![], uso: Consumo { mem_mb, ..Default::default() } }
    }
    fn problema(regra: &str) -> Problema {
        Problema { regra: regra.into(), alvo: "Word".into(), nivel: Nivel::Atencao, quando: Quando::Hoje, confianca: Confianca::Provavel, titulo: String::new(), simples: String::new(), faca: None, acao: None, compra: None, porque: String::new(), passos: vec![], aviso: None }
    }

    #[test]
    fn nunca_sugere_fechar_o_windows_nem_o_antivirus() {
        let l = [item("svchost.exe", 9000., Grupo::Windows), item("MsMpEng.exe", 8000., Grupo::SegundoPlano), item("chrome.exe", 700., Grupo::Aplicativos), item("word.exe", 100., Grupo::Aplicativos)];
        let s = solucoes(&problema("falta-memoria"), &l);
        assert_eq!(s[0].botao, Some(("Fechar", Faz::Fechar("chrome.exe".into()))));
        assert_eq!(s.len(), 3);
        // Sem programas lidos ainda, sobram os outros passos.
        assert_eq!(solucoes(&problema("falta-memoria"), &[]).len(), 2);
        assert!(solucoes(&problema("bateria-gasta"), &l).is_empty());
    }
}
