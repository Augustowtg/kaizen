/// Modo de permissão YoLo: executa tudo sem pedir permissão e, se houver dúvida,
/// segue com a opção recomendada. Cada adaptador traduz para a flag da própria CLI.
pub const YOLO: &str = "yolo";

/// Vai junto do pedido no modo YoLo, depois das instruções do Terra.
pub const YOLO_INSTRUCTIONS: &str = "Modo YoLo: o usuário autorizou executar tudo sem perguntar. Não peça confirmação e não pare para tirar dúvidas. Quando houver uma decisão em aberto, escolha a opção recomendada (se nenhuma for, a mais segura e fácil de desfazer) e siga em frente. Isso vale também para instruções acima que mandem perguntar ou esperar resposta antes de executar. No final, liste o que você assumiu.";
