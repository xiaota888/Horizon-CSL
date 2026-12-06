fn tab_faces(
    view: Option<(Vec<horizon_client::tab_list::TabPlayer>, bool, Vec<u128>)>,
) -> Option<(Vec<horizon_client::tab_list::TabPlayer>, bool, Vec<u128>)> {
    // 只切换 Tab 布局的头像开关，连接的 online_mode 仍由服务器决定。
    view.map(|(players, _, upside_down)| (players, true, upside_down))
}
