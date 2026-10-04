use super::*;

#[test]
#[allow(deprecated)]
fn status_row_sits_between_controls_and_tabs_and_wraps_without_overlap() {
    for width in [640.0, 1280.0, 3840.0] {
        let ctx = egui::Context::default();
        let mut status_rect = egui::Rect::NOTHING;
        let mut controls_rect = egui::Rect::NOTHING;
        let mut tabs_rect = egui::Rect::NOTHING;
        let mut label_rects = Vec::new();
        let mut bounds = egui::Rect::NOTHING;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 600.0),
            )),
            ..Default::default()
        };
        let mut draw = |root_ui: &mut egui::Ui| {
            label_rects.clear();
            egui::Panel::top("toolbar").show(root_ui, |ui| {
                    bounds = ui.max_rect();
                    controls_rect = ui
                        .horizontal(|ui| {
                            ui.label("Symbol:");
                            let mut symbol = "CC".to_string();
                            ui.add(egui::TextEdit::singleline(&mut symbol).desired_width(180.0));
                            let _ = ui.button("MN1");
                            let _ = ui.button("Auto → Alpaca");
                            let _ = ui.button("MTF");
                        })
                        .response
                        .rect;
                    status_rect = render_toolbar_status_row(ui, |ui| {
                        label_rects.push(ui.small("~").rect);
                        ui.separator();
                        label_rects.push(
                            ui.label(
                                egui::RichText::new(
                                    "● Connected [Alpaca (REST + WS) x3 + Kraken (REST + WS) + Yahoo + GDELT + CoinDesk]",
                                )
                                .color(UP)
                                .small(),
                            )
                            .rect,
                        );
                        label_rects.push(
                            ui.label(
                                egui::RichText::new("[US equities PRE-MARKET · Core in 2h 11m]")
                                    .color(session_status_color("US equities PRE-MARKET"))
                                    .small(),
                            )
                            .rect,
                        );
                        render_account_chip(ui, "[Kraken (Live) $25000]".into(), UP, false);
                        for account in (1..=3).rev() {
                            render_account_chip(
                                ui,
                                format!("[Alpaca {account} (Paper) $100000]"),
                                egui::Color32::WHITE,
                                account == 1,
                            );
                        }
                    })
                    .response
                    .rect;
                });
            tabs_rect = egui::Panel::top("tabs")
                .show(root_ui, |ui| {
                    ui.horizontal(|ui| {
                        let _ = ui.button("CC [MN1]");
                        let _ = ui.button("+");
                    });
                })
                .response
                .rect;
        };
        // Panels remember their height between frames; warm up before inspecting
        // paint output so first-frame clipping cannot hide status labels.
        // No painter is attached to this headless test, so discard texture uploads explicitly.
        ctx.run_ui(input.clone(), &mut draw).textures_delta.clear();
        let mut output = ctx.run_ui(input, draw);
        output.textures_delta.clear();
        assert!(
            status_rect.top() >= controls_rect.bottom(),
            "{width}px: status overlaps controls"
        );
        assert!(
            tabs_rect.top() >= status_rect.bottom(),
            "{width}px: tabs overlap status"
        );
        assert!(status_rect.left() >= bounds.left() - 1.0);
        assert!(status_rect.right() <= bounds.right() + 1.0);
        for rect in label_rects {
            assert!(
                status_rect.contains_rect(rect),
                "{width}px: label outside status row: {rect:?}"
            );
        }
        // Check painted text, including the deliberately offset bold overpaint,
        // not just allocated response rectangles. Font pixel rounding and the
        // 0.45px bold offset need a small horizontal tolerance, not exact equality.
        let mut status_text_count = 0;
        for shape in &output.shapes {
            if let egui::epaint::Shape::Text(text) = &shape.shape {
                let value = text.galley.text();
                if value.contains("Connected") || value.starts_with('[') || value == "~" {
                    status_text_count += 1;
                    let rect = text.galley.rect.translate(text.pos.to_vec2());
                    assert!(
                        rect.top() >= controls_rect.bottom(),
                        "{width}px: painted text overlaps controls: {value}"
                    );
                    assert!(
                        rect.bottom() <= tabs_rect.top(),
                        "{width}px: painted text overlaps tabs: {value}"
                    );
                    assert!(
                        rect.left() >= bounds.left() - 1.0,
                        "{width}px: text outside left edge: {value}"
                    );
                    assert!(
                        rect.right() <= bounds.right() + 1.0,
                        "{width}px: text outside right edge: {value}"
                    );
                }
            }
        }
        assert!(
            status_text_count >= 8,
            "{width}px: missing status widgets or primary bold overpaint: {status_text_count}"
        );
        if width == 640.0 {
            assert!(
                status_rect.height() > controls_rect.height(),
                "narrow status row should wrap"
            );
        }
    }
}

#[test]
#[allow(deprecated)]
fn offline_status_row_remains_separate() {
    egui::__run_test_ui(|ui| {
        let controls = ui
            .horizontal(|ui| {
                ui.label("Symbol: CC");
            })
            .response
            .rect;
        let status = render_toolbar_status_row(ui, |ui| {
            ui.small("~");
            ui.separator();
            ui.small("○ OFFLINE [no sources]");
        })
        .response
        .rect;
        let tabs = ui
            .horizontal(|ui| {
                ui.label("CC [MN1]");
            })
            .response
            .rect;
        assert!(status.top() >= controls.bottom());
        assert!(tabs.top() >= status.bottom());
    });
}
