use super::Monitor;
use gtk::prelude::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

pub fn launch(monitors: Vec<Monitor>) {
    let monitors = Rc::new(RefCell::new(monitors));
    let app = gtk::Application::builder()
        .application_id("io.github.JstexKU.HyprMC")
        .build();
    app.connect_activate(move |app| {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
        root.set_margin_top(16);
        root.set_margin_bottom(16);
        root.set_margin_start(16);
        root.set_margin_end(16);
        let heading = gtk::Label::new(Some("Monitor arrangement"));
        heading.add_css_class("title-2");
        root.append(&heading);
        let canvas = gtk::DrawingArea::builder()
            .content_width(240)
            .content_height(200)
            .hexpand(true)
            .vexpand(true)
            .build();
        let selected = Rc::new(Cell::new(0usize));
        let viewport = Rc::new(Cell::new((1.0, 0.0, 0.0)));
        let dragging = Rc::new(Cell::new(None::<(usize, i32, i32, f64)>));
        let draw_selected = selected.clone();
        let draw_view = viewport.clone();
        let draw_drag = dragging.clone();
        let data = monitors.clone();
        canvas.set_draw_func(move |_, cr, width, height| {
            cr.set_source_rgba(0.5, 0.6, 0.7, 0.12);
            cr.set_line_width(1.0);
            for x in (0..width).step_by(24) {
                cr.move_to(x as f64, 0.0);
                cr.line_to(x as f64, height as f64);
            }
            for y in (0..height).step_by(24) {
                cr.move_to(0.0, y as f64);
                cr.line_to(width as f64, y as f64);
            }
            let _ = cr.stroke();
            let borrowed = data.borrow();
            let active: Vec<_> = borrowed
                .iter()
                .filter(|m| !m.disabled && m.scale > 0.0)
                .collect();
            if active.is_empty() {
                return;
            }
            let left = active
                .iter()
                .map(|m| m.x as f64)
                .fold(f64::INFINITY, f64::min);
            let top = active
                .iter()
                .map(|m| m.y as f64)
                .fold(f64::INFINITY, f64::min);
            let right = active
                .iter()
                .map(|m| m.x as f64 + m.logical_size().0)
                .fold(f64::NEG_INFINITY, f64::max);
            let bottom = active
                .iter()
                .map(|m| m.y as f64 + m.logical_size().1)
                .fold(f64::NEG_INFINITY, f64::max);
            let fit = ((width as f64 - 32.0) / (right - left))
                .min((height as f64 - 32.0) / (bottom - top));
            if !fit.is_finite() || fit <= 0.0 {
                return;
            }
            if draw_drag.get().is_none() {
                draw_view.set((
                    fit,
                    (width as f64 - (right - left) * fit) / 2.0 - left * fit,
                    (height as f64 - (bottom - top) * fit) / 2.0 - top * fit,
                ));
            }
            let (s, ox, oy) = draw_view.get();
            for (i, m) in borrowed
                .iter()
                .enumerate()
                .filter(|(_, m)| !m.disabled && m.scale > 0.0)
            {
                let (w, h) = m.logical_size();
                let x = ox + m.x as f64 * s;
                let y = oy + m.y as f64 * s;
                cr.rectangle(x, y, w * s, h * s);
                if i == draw_selected.get() {
                    cr.set_source_rgb(0.13, 0.38, 0.45);
                } else {
                    cr.set_source_rgb(0.13, 0.20, 0.27);
                }
                let _ = cr.fill_preserve();
                cr.set_source_rgb(0.25, 0.75, 0.85);
                let _ = cr.stroke();
                cr.set_source_rgb(1.0, 1.0, 1.0);
                cr.set_font_size(14.0);
                let _ = cr.save();
                cr.rectangle(x, y, w * s, h * s);
                cr.clip();
                for (j, line) in [
                    m.name.clone(),
                    m.description.clone(),
                    format!("{} × {} · {:.0} Hz", m.width, m.height, m.refresh_rate),
                ]
                .iter()
                .enumerate()
                {
                    cr.set_font_size(if j == 0 { 16.0 } else { 11.0 });
                    if let Ok(ext) = cr.text_extents(line) {
                        if ext.width() > w * s - 12.0 {
                            cr.set_font_size((11.0 * (w * s - 12.0) / ext.width()).max(7.0));
                        }
                    }
                    if let Ok(ext) = cr.text_extents(line) {
                        cr.move_to(
                            x + (w * s - ext.width()) / 2.0 - ext.x_bearing(),
                            y + h * s / 2.0 + (j as f64 - 1.0) * 18.0,
                        );
                        let _ = cr.show_text(line);
                    }
                }
                let _ = cr.restore();
            }
        });
        root.append(&canvas);
        let picker = gtk::ComboBoxText::new();
        for m in monitors.borrow().iter() {
            picker.append_text(&m.name);
        }
        picker.set_active(Some(0));
        let controls = gtk::Grid::builder()
            .column_spacing(12)
            .row_spacing(8)
            .hexpand(true)
            .build();
        add_field(&controls, 0, "Display", &picker);
        let rotation = gtk::ComboBoxText::new();
        for name in [
            "0°",
            "90°",
            "180°",
            "270°",
            "Flipped",
            "Flipped 90°",
            "Flipped 180°",
            "Flipped 270°",
        ] {
            rotation.append_text(name);
        }
        add_field(&controls, 1, "Orientation", &rotation);
        let modes = gtk::ComboBoxText::new();
        add_field(&controls, 2, "Resolution / refresh rate", &modes);
        let scale = gtk::SpinButton::with_range(0.5, 4.0, 0.05);
        scale.set_digits(2);
        let pos_x = gtk::SpinButton::with_range(-100000.0, 100000.0, 1.0);
        let pos_y = gtk::SpinButton::with_range(-100000.0, 100000.0, 1.0);
        add_field(&controls, 3, "Scale", &scale);
        let positions = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .max_children_per_line(2)
            .min_children_per_line(1)
            .column_spacing(8)
            .row_spacing(4)
            .build();
        for (label, spin) in [("X", &pos_x), ("Y", &pos_y)] {
            let pair = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            pair.append(&gtk::Label::new(Some(label)));
            pair.append(spin);
            positions.insert(&pair, -1);
        }
        add_field(&controls, 4, "Position", &positions);
        root.append(&controls);
        let syncing = Rc::new(Cell::new(false));
        let refresh: Rc<dyn Fn()> = {
            let data = monitors.clone();
            let selected = selected.clone();
            let rotation = rotation.clone();
            let modes = modes.clone();
            let syncing = syncing.clone();
            let scale = scale.clone();
            let pos_x = pos_x.clone();
            let pos_y = pos_y.clone();
            Rc::new(move || {
                syncing.set(true);
                modes.remove_all();
                if let Some(m) = data.borrow().get(selected.get()) {
                    scale.set_value(m.scale);
                    pos_x.set_value(m.x as f64);
                    pos_y.set_value(m.y as f64);
                    rotation.set_active(Some(m.transform as u32));
                    let mut unique = std::collections::HashSet::new();
                    for mode in &m.available_modes {
                        if unique.insert(mode) {
                            modes.append(Some(mode), mode);
                        }
                    }
                    let current = m
                        .available_modes
                        .iter()
                        .filter_map(|s| parse_mode(s).map(|v| (s, v)))
                        .filter(|(_, v)| v.0 == m.width && v.1 == m.height)
                        .min_by(|a, b| {
                            (a.1 .2 - m.refresh_rate)
                                .abs()
                                .total_cmp(&(b.1 .2 - m.refresh_rate).abs())
                        });
                    if let Some((id, _)) = current {
                        modes.set_active_id(Some(id));
                    }
                }
                syncing.set(false);
            })
        };
        {
            let selected = selected.clone();
            let refresh = refresh.clone();
            let canvas = canvas.clone();
            picker.connect_changed(move |p| {
                if let Some(i) = p.active() {
                    selected.set(i as usize);
                    refresh();
                    canvas.queue_draw();
                }
            });
        }
        {
            let data = monitors.clone();
            let selected = selected.clone();
            let canvas = canvas.clone();
            let syncing = syncing.clone();
            let refresh = refresh.clone();
            rotation.connect_changed(move |r| {
                if syncing.get() {
                    return;
                }
                if let Some(t) = r.active() {
                    if let Some(m) = data.borrow_mut().get_mut(selected.get()) {
                        let old = m.logical_size().1;
                        m.transform = t as u8;
                        m.y += (old - m.logical_size().1).round() as i32;
                    }
                    refresh();
                    canvas.queue_draw();
                }
            });
        }
        {
            let data = monitors.clone();
            let selected = selected.clone();
            let canvas = canvas.clone();
            let syncing = syncing.clone();
            let refresh = refresh.clone();
            modes.connect_changed(move |p| {
                if syncing.get() {
                    return;
                }
                if let Some((w, h, hz)) = p.active_id().and_then(|s| parse_mode(s.as_str())) {
                    if let Some(m) = data.borrow_mut().get_mut(selected.get()) {
                        let old = m.logical_size().1;
                        m.width = w;
                        m.height = h;
                        m.refresh_rate = hz;
                        m.y += (old - m.logical_size().1).round() as i32;
                    }
                    refresh();
                    canvas.queue_draw();
                }
            });
        }
        for (kind, spin) in [(0, scale), (1, pos_x), (2, pos_y)] {
            let data = monitors.clone();
            let selected = selected.clone();
            let syncing = syncing.clone();
            let canvas = canvas.clone();
            let refresh = refresh.clone();
            spin.connect_value_changed(move |spin| {
                if syncing.get() {
                    return;
                }
                if let Some(m) = data.borrow_mut().get_mut(selected.get()) {
                    match kind {
                        0 => {
                            let old = m.logical_size().1;
                            m.scale = spin.value();
                            m.y += (old - m.logical_size().1).round() as i32;
                        }
                        1 => m.x = spin.value_as_int(),
                        _ => m.y = spin.value_as_int(),
                    }
                }
                refresh();
                canvas.queue_draw();
            });
        }
        refresh();
        let drag = gtk::GestureDrag::new();
        {
            let data = monitors.clone();
            let viewport = viewport.clone();
            let dragging = dragging.clone();
            let picker = picker.clone();
            drag.connect_drag_begin(move |_, x, y| {
                let (s, ox, oy) = viewport.get();
                let hit = {
                    let data = data.borrow();
                    data.iter()
                        .enumerate()
                        .rev()
                        .find(|(_, m)| {
                            let (w, h) = m.logical_size();
                            let px = ox + m.x as f64 * s;
                            let py = oy + m.y as f64 * s;
                            !m.disabled && x >= px && x <= px + w * s && y >= py && y <= py + h * s
                        })
                        .map(|(i, m)| (i, m.x, m.y, s))
                };
                dragging.set(hit);
                if let Some((i, _, _, _)) = hit {
                    picker.set_active(Some(i as u32));
                }
            });
        }
        {
            let data = monitors.clone();
            let dragging = dragging.clone();
            let canvas = canvas.clone();
            let refresh = refresh.clone();
            drag.connect_drag_update(move |_, dx, dy| {
                if let Some((i, x, y, s)) = dragging.get() {
                    let mut data = data.borrow_mut();
                    let (w, h) = data[i].logical_size();
                    let mut nx = x as f64 + dx / s;
                    let mut ny = y as f64 + dy / s;
                    let threshold = 12.0 / s;
                    let mut best_x = threshold;
                    let mut best_y = threshold;
                    let (raw_x, raw_y) = (nx, ny);
                    for (j, m) in data.iter().enumerate() {
                        if j == i || m.disabled {
                            continue;
                        }
                        let (ow, oh) = m.logical_size();
                        let (mx, my) = (m.x as f64, m.y as f64);
                        for target in [mx - w, mx, mx + ow - w, mx + ow] {
                            let d = (target - raw_x).abs();
                            if d < best_x {
                                best_x = d;
                                nx = target;
                            }
                        }
                        for target in [my - h, my, my + oh - h, my + oh] {
                            let d = (target - raw_y).abs();
                            if d < best_y {
                                best_y = d;
                                ny = target;
                            }
                        }
                    }
                    data[i].x = nx.round() as i32;
                    data[i].y = ny.round() as i32;
                    drop(data);
                    refresh();
                    canvas.queue_draw();
                }
            });
        }
        {
            let dragging = dragging.clone();
            let canvas = canvas.clone();
            drag.connect_drag_end(move |_, _, _| {
                dragging.set(None);
                canvas.queue_draw();
            });
        }
        canvas.add_controller(drag);
        let external = Rc::new(Cell::new(false));
        let baseline = Rc::new(RefCell::new(
            serde_json::to_string(&*monitors.borrow()).expect("serialize monitor snapshot"),
        ));
        let reset = gtk::Button::with_label("Reset preview");
        {
            let data = monitors.clone();
            let canvas = canvas.clone();
            let refresh = refresh.clone();
            let original = baseline.clone();
            reset.connect_clicked(move |_| {
                if let Ok(snapshot) = serde_json::from_str::<Vec<Monitor>>(&original.borrow()) {
                    *data.borrow_mut() = snapshot;
                    refresh();
                    canvas.queue_draw();
                }
            });
        }
        let footer = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let status = gtk::Label::new(Some("Preview only"));
        status.set_hexpand(true);
        status.set_xalign(0.0);
        status.set_wrap(true);
        let apply = gtk::Button::with_label("Apply");
        apply.add_css_class("suggested-action");
        let warning = gtk::Label::new(None);
        warning.set_wrap(true);
        warning.set_xalign(0.0);
        warning.add_css_class("warning");
        warning.set_margin_top(6);
        warning.set_margin_bottom(6);
        warning.set_margin_start(12);
        warning.set_margin_end(12);
        let warning_bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        warning_bar.add_css_class("card");
        let warning_icon = gtk::Image::from_icon_name("dialog-warning-symbolic");
        warning_icon.add_css_class("warning");
        warning_icon.set_margin_start(12);
        warning_bar.append(&warning_icon);
        warning_bar.append(&warning);
        warning_bar.set_visible(false);
        root.append(&warning_bar);
        let reload = gtk::Button::with_label("Refresh");
        footer.append(&status);
        let footer_actions = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .max_children_per_line(3)
            .min_children_per_line(1)
            .column_spacing(8)
            .row_spacing(4)
            .homogeneous(false)
            .build();
        for b in [&reload, &reset, &apply] {
            footer_actions.insert(b, -1);
        }
        footer.append(&footer_actions);
        root.append(&footer);
        {
            let data = monitors.clone();
            let canvas = canvas.clone();
            let refresh = refresh.clone();
            let baseline = baseline.clone();
            let status = status.clone();
            let root = root.clone();
            apply.connect_clicked(move |_| {
                use std::io::{BufRead, Write};
                use std::process::{Command, Stdio};
                let payload = match serde_json::to_string(&*data.borrow()) {
                    Ok(v) => v,
                    Err(e) => {
                        status.set_text(&e.to_string());
                        return;
                    }
                };
                let mut child = match std::env::current_exe().and_then(|exe| {
                    Command::new(exe)
                        .arg("transaction-worker")
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .spawn()
                }) {
                    Ok(c) => c,
                    Err(e) => {
                        status.set_text(&e.to_string());
                        return;
                    }
                };
                let mut input = child.stdin.take().expect("piped stdin");
                if writeln!(input, "{}", payload).is_err() {
                    drop(input);
                    let _ = child.wait();
                    status.set_text("Could not start transaction");
                    return;
                }
                let output = child.stdout.take().expect("piped stdout");
                let (ready_tx, ready_rx) = std::sync::mpsc::channel();
                let (decision_tx, decision_rx) = std::sync::mpsc::channel::<bool>();
                let (done_tx, done_rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let mut line = String::new();
                    let mut reader = std::io::BufReader::new(output);
                    let ready = reader.read_line(&mut line).is_ok() && line.trim() == "READY";
                    if ready {
                        let _ = ready_tx.send(std::time::Instant::now());
                        if decision_rx.recv().unwrap_or(false) {
                            let _ = writeln!(input, "KEEP");
                            let _ = input.flush();
                        }
                    }
                    drop(input);
                    let mut outcome = String::new();
                    let _ = reader.read_line(&mut outcome);
                    let result = child
                        .wait_with_output()
                        .map(|o| {
                            if o.status.success() {
                                Ok(outcome.trim().to_owned())
                            } else {
                                Err(String::from_utf8_lossy(&o.stderr).into_owned())
                            }
                        })
                        .unwrap_or_else(|e| Err(e.to_string()));
                    let _ = done_tx.send(result);
                });
                root.set_sensitive(false);
                status.set_text("Applying temporary settings…");
                let dialog = gtk::Dialog::builder()
                    .title("Keep display settings?")
                    .modal(true)
                    .build();
                if let Some(parent) = root.root().and_then(|r| r.downcast::<gtk::Window>().ok()) {
                    dialog.set_transient_for(Some(&parent));
                }
                dialog.add_button("Revert", gtk::ResponseType::Cancel);
                let keep_button = dialog.add_button("Keep changes", gtk::ResponseType::Accept);
                keep_button.add_css_class("suggested-action");
                dialog.set_default_response(gtk::ResponseType::Cancel);
                dialog.content_area().set_spacing(12);
                dialog.content_area().set_margin_top(20);
                dialog.content_area().set_margin_bottom(20);
                dialog.content_area().set_margin_start(24);
                dialog.content_area().set_margin_end(24);
                let countdown = gtk::Label::new(Some("Reverting automatically…"));
                dialog.content_area().append(&countdown);
                let decision = Rc::new(RefCell::new(Some(decision_tx)));
                {
                    let decision = decision.clone();
                    dialog.connect_response(move |d, r| {
                        if let Some(tx) = decision.borrow_mut().take() {
                            let _ = tx.send(r == gtk::ResponseType::Accept);
                        }
                        d.hide();
                    });
                }
                let baseline = baseline.clone();
                let data = data.clone();
                let canvas = canvas.clone();
                let refresh = refresh.clone();
                let status = status.clone();
                let root = root.clone();
                let mut started = None;
                gtk::glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
                    if let Ok(result) = done_rx.try_recv() {
                        dialog.close();
                        root.set_sensitive(true);
                        match crate::backend::snapshot() {
                            Ok(live) => {
                                let mut current = data.borrow_mut();
                                for m in current.iter_mut() {
                                    if let Some(new) = live.iter().find(|n| n.name == m.name) {
                                        if let Ok(v) = serde_json::to_value(new)
                                            .and_then(serde_json::from_value)
                                        {
                                            *m = v;
                                        }
                                    }
                                }
                                if let Ok(value) = serde_json::to_string(&*current) {
                                    *baseline.borrow_mut() = value;
                                }
                                drop(current);
                                refresh();
                                canvas.queue_draw();
                            }
                            Err(e) => {
                                status.set_text(&format!("Refresh failed: {e}"));
                                return gtk::glib::ControlFlow::Break;
                            }
                        }
                        if result.is_err() {
                            status.add_css_class("error");
                        } else {
                            status.remove_css_class("error");
                        }
                        status.set_text(&match result {
                            Ok(outcome) => match outcome.as_str() {
                                "KEPT" => "Changes kept for this session".into(),
                                "REVERTED" => "Previous settings restored".into(),
                                _ => "No changes".into(),
                            },
                            Err(e) => e,
                        });
                        return gtk::glib::ControlFlow::Break;
                    }
                    if let Ok(t) = ready_rx.try_recv() {
                        started = Some(t);
                        dialog.present();
                    }
                    if let Some(t) = started {
                        let remaining = 15u64.saturating_sub(t.elapsed().as_secs());
                        countdown
                            .set_text(&format!("Reverting automatically in {remaining} seconds"));
                        if remaining == 0 {
                            if let Some(tx) = decision.borrow_mut().take() {
                                let _ = tx.send(false);
                            }
                            dialog.hide();
                        }
                    }
                    gtk::glib::ControlFlow::Continue
                });
            });
        }
        {
            let data = monitors.clone();
            let baseline = baseline.clone();
            let external = external.clone();
            let apply = apply.downgrade();
            let reset = reset.downgrade();
            let warning = warning.downgrade();
            let warning_bar = warning_bar.downgrade();
            let mut last_scan = std::time::Instant::now() - std::time::Duration::from_secs(2);
            let mut conflicts = Vec::new();
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
                let (Some(apply), Some(reset), Some(warning)) =
                    (apply.upgrade(), reset.upgrade(), warning.upgrade())
                else {
                    return gtk::glib::ControlFlow::Break;
                };
                if last_scan.elapsed() >= std::time::Duration::from_secs(1) {
                    conflicts = crate::backend::conflicting_managers();
                    last_scan = std::time::Instant::now();
                    if let Some(bar) = warning_bar.upgrade() {
                        bar.set_visible(!conflicts.is_empty());
                    }
                    warning.set_markup(&format!(
                        "<b>Conflicting display manager: {}</b>\nPause or stop it before applying.",
                        gtk::glib::markup_escape_text(&conflicts.join(", "))
                    ));
                }
                let dirty = serde_json::to_string(&*data.borrow())
                    .map(|v| v != *baseline.borrow())
                    .unwrap_or(false);
                apply.set_sensitive(dirty && conflicts.is_empty() && !external.get());
                reset.set_sensitive(dirty);
                gtk::glib::ControlFlow::Continue
            });
        }
        // Poll runtime state off the GTK thread; only adopt it when the preview is clean.
        let (live_tx, live_rx) = std::sync::mpsc::sync_channel(1);
        let (request_tx, request_rx) = std::sync::mpsc::sync_channel::<()>(1);
        std::thread::spawn(move || loop {
            let result = crate::backend::snapshot();
            if live_tx.send(result).is_err() {
                break;
            }
            match request_rx.recv_timeout(std::time::Duration::from_secs(2)) {
                Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        });
        let force = Rc::new(Cell::new(false));
        {
            let data = monitors.clone();
            let baseline = baseline.clone();
            let force = force.clone();
            let request = request_tx.clone();
            reload.connect_clicked(move |b| {
                if serde_json::to_string(&*data.borrow()).ok().as_ref() == Some(&*baseline.borrow())
                {
                    force.set(true);
                    let _ = request.try_send(());
                    return;
                }
                let dialog = gtk::MessageDialog::builder()
                    .modal(true)
                    .text("Discard preview changes?")
                    .secondary_text(
                        "Refresh will replace your preview with the current Hyprland state.",
                    )
                    .build();
                if let Some(p) = b.root().and_then(|r| r.downcast::<gtk::Window>().ok()) {
                    dialog.set_transient_for(Some(&p));
                }
                dialog.add_button("Cancel", gtk::ResponseType::Cancel);
                dialog.add_button("Refresh", gtk::ResponseType::Accept);
                dialog.set_default_response(gtk::ResponseType::Cancel);
                let force = force.clone();
                let request = request.clone();
                dialog.connect_response(move |d, r| {
                    if r == gtk::ResponseType::Accept {
                        force.set(true);
                        let _ = request.try_send(());
                    }
                    d.close();
                });
                dialog.present();
            });
        }
        {
            let data = monitors.clone();
            let baseline = baseline.clone();
            let external = external.clone();
            let root = root.downgrade();
            let canvas = canvas.downgrade();
            let picker = picker.downgrade();
            let status = status.downgrade();
            let selected = selected.clone();
            let dragging = dragging.clone();
            let refresh = refresh.clone();
            let mut last_dirty = false;
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
                let (Some(root), Some(canvas), Some(picker), Some(status)) = (
                    root.upgrade(),
                    canvas.upgrade(),
                    picker.upgrade(),
                    status.upgrade(),
                ) else {
                    return gtk::glib::ControlFlow::Break;
                };
                let Ok(result) = live_rx.try_recv() else {
                    return gtk::glib::ControlFlow::Continue;
                };
                if !root.is_sensitive() || dragging.get().is_some() {
                    return gtk::glib::ControlFlow::Continue;
                }
                let live = match result {
                    Ok(v) => v,
                    Err(e) => {
                        if force.replace(false) {
                            status.set_text(&format!("Refresh failed: {e}"));
                        }
                        return gtk::glib::ControlFlow::Continue;
                    }
                };
                let Ok(value) = serde_json::to_string(&live) else {
                    return gtk::glib::ControlFlow::Continue;
                };
                let dirty = serde_json::to_string(&*data.borrow())
                    .map(|v| v != *baseline.borrow())
                    .unwrap_or(true);
                let changed = value != *baseline.borrow();
                if dirty && changed && !force.get() {
                    external.set(true);
                    status.set_text(
                        "Hyprland changed externally. Refresh to discard preview before applying.",
                    );
                } else if force.replace(false) || (!dirty && changed) {
                    let name = data.borrow().get(selected.get()).map(|m| m.name.clone());
                    let index = live
                        .iter()
                        .position(|m| Some(&m.name) == name.as_ref())
                        .unwrap_or(0);
                    *data.borrow_mut() = live;
                    *baseline.borrow_mut() = value;
                    external.set(false);
                    selected.set(index);
                    picker.remove_all();
                    for m in data.borrow().iter() {
                        picker.append_text(&m.name);
                    }
                    if !data.borrow().is_empty() {
                        picker.set_active(Some(index as u32));
                    }
                    refresh();
                    canvas.queue_draw();
                    status.set_text("Synchronized with Hyprland");
                } else {
                    external.set(false);
                    if dirty != last_dirty {
                        status.set_text(if dirty {
                            "Unsaved preview changes"
                        } else {
                            "No changes"
                        });
                    }
                }
                last_dirty = serde_json::to_string(&*data.borrow())
                    .map(|v| v != *baseline.borrow())
                    .unwrap_or(false);
                gtk::glib::ControlFlow::Continue
            });
        }
        let stack = gtk::Stack::builder()
            .hexpand(true)
            .vexpand(true)
            .transition_type(gtk::StackTransitionType::Crossfade)
            .build();
        let scroll = gtk::ScrolledWindow::builder()
            .child(&root)
            .hscrollbar_policy(gtk::PolicyType::Automatic)
            .build();
        stack.add_titled(&scroll, Some("displays"), "Displays");
        stack.add_titled(
            &configuration_workspace(),
            Some("configuration"),
            "Configuration",
        );
        stack.connect_visible_child_name_notify(move |s| {
            if s.visible_child_name().as_deref() == Some("displays") {
                let _ = request_tx.try_send(());
            }
        });
        let sidebar = gtk::StackSidebar::new();
        sidebar.set_stack(&stack);
        sidebar.set_width_request(150);
        let top = gtk::StackSwitcher::new();
        top.set_stack(Some(&stack));
        top.set_halign(gtk::Align::Center);
        top.set_margin_top(6);
        top.set_margin_bottom(6);
        top.set_visible(false);
        let shell = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let separator = gtk::Separator::new(gtk::Orientation::Vertical);
        body.append(&sidebar);
        body.append(&separator);
        body.append(&stack);
        shell.append(&top);
        shell.append(&body);
        {
            let shell = shell.downgrade();
            let sidebar = sidebar.downgrade();
            let top = top.downgrade();
            let separator = separator.downgrade();
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(150), move || {
                let (Some(shell), Some(sidebar), Some(top), Some(separator)) = (
                    shell.upgrade(),
                    sidebar.upgrade(),
                    top.upgrade(),
                    separator.upgrade(),
                ) else {
                    return gtk::glib::ControlFlow::Break;
                };
                let compact = shell.width() < 1100;
                sidebar.set_visible(!compact);
                separator.set_visible(!compact);
                top.set_visible(compact);
                gtk::glib::ControlFlow::Continue
            });
        }
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("HyprMC")
            .default_width(940)
            .default_height(640)
            .child(&shell)
            .build();
        window.present();
    });
    app.run_with_args::<&str>(&[]);
}

fn parse_mode(s: &str) -> Option<(u32, u32, f64)> {
    let (size, hz) = s.split_once('@')?;
    let (w, h) = size.split_once('x')?;
    Some((
        w.parse().ok()?,
        h.parse().ok()?,
        hz.trim_end_matches("Hz").parse().ok()?,
    ))
}

fn add_field(grid: &gtk::Grid, row: i32, title: &str, widget: &impl IsA<gtk::Widget>) {
    let label = gtk::Label::new(Some(title));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_max_width_chars(16);
    widget.set_hexpand(true);
    grid.attach(&label, 0, row, 1, 1);
    grid.attach(widget, 1, row, 1, 1);
}

fn configuration_page() -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.set_margin_top(20);
    page.set_margin_bottom(20);
    page.set_margin_start(20);
    page.set_margin_end(20);
    let heading = gtk::Label::new(Some("Configuration inspector"));
    heading.add_css_class("title-1");
    heading.set_xalign(0.0);
    page.append(&heading);
    let note = gtk::Label::new(Some(
        "Read-only scan. Default path is a candidate, not a verified active configuration.",
    ));
    note.set_wrap(true);
    note.set_xalign(0.0);
    page.append(&note);
    let path = gtk::Entry::new();
    path.set_hexpand(true);
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")));
    if let Some(base) = base {
        let lua = base.join("hypr/hyprland.lua");
        let conf = base.join("hypr/hyprland.conf");
        path.set_text(if lua.exists() {
            lua.to_str().unwrap_or("")
        } else {
            conf.to_str().unwrap_or("")
        });
    }
    if let Ok(d) = crate::resolver::discover() {
        path.set_text(&d.root.to_string_lossy());
    }
    let scan = gtk::Button::with_label("Scan");
    let detect = gtk::Button::with_label("Detect");
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    bar.append(&path);
    bar.append(&scan);
    bar.append(&detect);
    page.append(&bar);
    let output = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let summary = gtk::Label::new(None);
    summary.set_xalign(0.0);
    summary.set_wrap(true);
    page.append(&summary);
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .child(&output)
        .build();
    page.append(&scroll);
    let refresh: Rc<dyn Fn()> = {
        let path = path.clone();
        Rc::new(move || {
            let value = path.text();
            while let Some(child) = output.first_child() {
                output.remove(&child);
            }
            let runtime = crate::resolver::discover();
            let matched = runtime
                .as_ref()
                .ok()
                .filter(|d| std::fs::canonicalize(value.as_str()).ok().as_ref() == Some(&d.root));
            note.set_text(&match matched {
                Some(d) => format!(
                    "Provider: {} · {} loaded module candidates · Root candidate",
                    d.provider,
                    d.modules.len()
                ),
                None => "Manual static scan — runtime root not matched".into(),
            });
            let result = if let Some(d) = matched {
                d.report().map_err(|e| e.to_string())
            } else {
                crate::config::inspect(std::path::Path::new(value.as_str()))
                    .map_err(|e| e.to_string())
            };
            match result {
                Ok(mut lines) => {
                    if let Some(d) = matched {
                        lines.extend(d.warnings.iter().map(|w| format!("Manual inspection: {w}")));
                    }
                    let files = lines.iter().filter(|l| l.starts_with("File:")).count();
                    let relevant: std::collections::HashSet<_> = lines
                        .iter()
                        .filter_map(|l| l.strip_prefix("Monitor rule: "))
                        .filter_map(|l| l.rsplit_once(':').map(|(p, _)| p))
                        .collect();
                    let rules = lines
                        .iter()
                        .filter(|l| l.starts_with("Monitor rule:"))
                        .count();
                    let warnings = lines
                        .iter()
                        .filter(|l| {
                            l.starts_with("Manual inspection")
                                || l.starts_with("Unresolved ")
                                || l.strip_prefix("Repeated reference: ")
                                    .is_some_and(|p| relevant.contains(p))
                        })
                        .count();
                    summary.set_text(&format!("{} monitor files · {rules} monitor rules · {files} scanned · {warnings} warnings",relevant.len()));
                    for (title, prefixes) in [
                        (
                            "Review required",
                            vec!["Manual inspection", "Repeated reference"],
                        ),
                        ("Monitor rules — discovery order", vec!["Monitor rule:"]),
                        ("Monitor configuration files", vec!["File:"]),
                        ("Other findings", vec![]),
                    ] {
                        let entries: Vec<_> = lines
                            .iter()
                            .filter(|l| {
                                if let Some(p) = l.strip_prefix("File: ") {
                                    return title == "Monitor configuration files"
                                        && relevant.contains(p);
                                }
                                if let Some(p) = l.strip_prefix("Repeated reference: ") {
                                    return title == "Review required" && relevant.contains(p);
                                }
                                true
                            })
                            .filter(|l| {
                                if prefixes.is_empty() {
                                    ![
                                        "Manual inspection",
                                        "Repeated reference",
                                        "Monitor rule:",
                                        "File:",
                                    ]
                                    .iter()
                                    .any(|p| l.starts_with(p))
                                } else {
                                    prefixes.iter().any(|p| l.starts_with(p))
                                }
                            })
                            .collect();
                        if entries.is_empty() {
                            continue;
                        }
                        let heading = gtk::Label::new(Some(title));
                        heading.set_xalign(0.0);
                        heading.add_css_class("heading");
                        output.append(&heading);
                        let list = gtk::ListBox::new();
                        list.set_selection_mode(gtk::SelectionMode::None);
                        list.add_css_class("boxed-list");
                        for entry in entries {
                            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                            row.set_margin_top(8);
                            row.set_margin_bottom(8);
                            row.set_margin_start(10);
                            row.set_margin_end(10);
                            let icon = gtk::Image::from_icon_name(if title == "Review required" {
                                "dialog-warning-symbolic"
                            } else {
                                "text-x-generic-symbolic"
                            });
                            row.append(&icon);
                            let display = if let Some(p) = entry.strip_prefix("File: ") {
                                format!(
                                    "{p}\n{}",
                                    if matched.is_some_and(|d| d
                                        .modules
                                        .contains(std::path::Path::new(p)))
                                    {
                                        "Loaded module candidate"
                                    } else {
                                        "Static discovery"
                                    }
                                )
                            } else {
                                entry.to_string()
                            };
                            let label = gtk::Label::new(Some(&display));
                            label.set_wrap(true);
                            label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                            label.set_xalign(0.0);
                            label.set_hexpand(true);
                            label.set_selectable(true);
                            row.append(&label);
                            list.append(&row);
                        }
                        output.append(&list);
                    }
                }
                Err(e) => summary.set_text(&format!("Scan failed: {e}")),
            }
        })
    };
    refresh();
    {
        let refresh = refresh.clone();
        scan.connect_clicked(move |_| refresh());
    }
    detect.connect_clicked(move |_| {
        if let Ok(d) = crate::resolver::discover() {
            path.set_text(&d.root.to_string_lossy());
        }
        refresh();
    });
    page
}

fn configuration_workspace() -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let stack = gtk::Stack::builder().hexpand(true).vexpand(true).build();
    stack.add_titled(&configuration_page(), Some("inspector"), "Inspector");
    stack.add_titled(&backups_page(), Some("backups"), "Backups");
    let (archives, refresh_archives) = archives_page();
    stack.add_titled(&archives, Some("archives"), "Archives");
    stack.connect_visible_child_name_notify(move |s| {
        if s.visible_child_name().as_deref() == Some("archives") {
            refresh_archives();
        }
    });
    let export = gtk::Box::new(gtk::Orientation::Vertical, 12);
    export.set_margin_top(16);
    export.set_margin_bottom(16);
    export.set_margin_start(20);
    export.set_margin_end(20);
    let note=gtk::Label::new(Some("Export current Hyprland geometry to a new file. Additional monitor options are not included. Existing files and configuration imports are not changed."));
    note.set_wrap(true);
    note.set_xalign(0.0);
    export.append(&note);
    let format = gtk::ComboBoxText::new();
    format.append(Some("lua"), "Lua (.lua)");
    format.append(Some("conf"), "Legacy (.conf)");
    format.set_active_id(Some("lua"));
    export.append(&format);
    let view = gtk::TextView::new();
    view.set_editable(false);
    view.set_monospace(true);
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.set_top_margin(12);
    view.set_left_margin(12);
    view.set_right_margin(12);
    let buffer = view.buffer();
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .child(&view)
        .build();
    export.append(&scroll);
    let status = gtk::Label::new(None);
    status.set_xalign(0.0);
    status.set_wrap(true);
    export.append(&status);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_halign(gtk::Align::End);
    let refresh_button = gtk::Button::with_label("Refresh");
    let copy = gtk::Button::with_label("Copy");
    let save = gtk::Button::with_label("Save as…");
    save.set_sensitive(false);
    let replace = gtk::Button::with_label("Replace file…");
    replace.set_sensitive(false);
    actions.append(&refresh_button);
    actions.append(&copy);
    actions.append(&save);
    actions.append(&replace);
    export.append(&actions);
    let refresh: Rc<dyn Fn()> = {
        let format = format.clone();
        let buffer = buffer.clone();
        let status = status.clone();
        let copy = copy.clone();
        let save = save.clone();
        let replace = replace.clone();
        Rc::new(move || {
            match crate::backend::snapshot().and_then(|m| {
                crate::backend::render_config(&m, format.active_id().as_deref().unwrap_or("lua"))
            }) {
                Ok(value) => {
                    buffer.set_text(&value);
                    status.set_text("Current runtime geometry");
                    copy.set_sensitive(true);
                    save.set_sensitive(true);
                    replace.set_sensitive(true);
                }
                Err(e) => {
                    buffer.set_text("");
                    status.set_text(&e);
                    copy.set_sensitive(false);
                    save.set_sensitive(false);
                    replace.set_sensitive(false);
                }
            }
        })
    };
    {
        let refresh = refresh.clone();
        format.connect_changed(move |_| refresh());
    }
    {
        let refresh = refresh.clone();
        refresh_button.connect_clicked(move |_| refresh());
    }
    {
        let buffer = buffer.clone();
        let status = status.clone();
        copy.connect_clicked(move |button| {
            let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
            button.clipboard().set_text(text.as_str());
            status.set_text("Copied configuration");
        });
    }
    {
        let buffer = buffer.clone();
        let format = format.clone();
        let status = status.clone();
        save.connect_clicked(move |b| {
            let content = buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string();
            let kind = format
                .active_id()
                .map(|s| s.to_string())
                .unwrap_or_else(|| "lua".into());
            let parent = b.root().and_then(|r| r.downcast::<gtk::Window>().ok());
            let dialog = gtk::FileChooserNative::new(
                Some("Save monitor configuration as new file"),
                parent.as_ref(),
                gtk::FileChooserAction::Save,
                Some("Save"),
                Some("Cancel"),
            );
            dialog.set_current_name(&format!("hyprmc-monitors.{kind}"));
            let status = status.clone();
            dialog.connect_response(move |d, r| {
                if r == gtk::ResponseType::Accept {
                    match d.file().and_then(|f| f.path()) {
                        Some(p) => status.set_text(&match crate::backup::save_export(
                            &p, &kind, &content,
                        ) {
                            Ok(()) => format!("Saved {} — not automatically imported", p.display()),
                            Err(e) => format!("Save failed: {e}"),
                        }),
                        None => status.set_text("Choose a local file"),
                    }
                }
                d.destroy();
            });
            dialog.show();
        });
    }
    {
        let buffer = buffer.clone();
        let format = format.clone();
        let status = status.clone();
        replace.connect_clicked(move |b|{
        let content=buffer.text(&buffer.start_iter(),&buffer.end_iter(),false).to_string();
        let kind=format.active_id().map(|s|s.to_string()).unwrap_or_else(||"lua".into());
        let parent=b.root().and_then(|r|r.downcast::<gtk::Window>().ok());
        let chooser=gtk::FileChooserNative::new(Some("Choose existing monitor configuration"),parent.as_ref(),gtk::FileChooserAction::Open,Some("Review replacement"),Some("Cancel"));
        let status=status.clone();
        chooser.connect_response(move |d,r|{
            if r==gtk::ResponseType::Accept{
                if let Some(p)=d.file().and_then(|f|f.path()){
                    let expected=match std::fs::read(&p){Ok(v)=>v,Err(e)=>{status.set_text(&e.to_string());d.destroy();return;}};
                    let dialog=gtk::Dialog::builder().title("Review configuration replacement").modal(true).default_width(700).default_height(500).build();
                    if let Some(parent)=parent.as_ref(){dialog.set_transient_for(Some(parent));}
                    dialog.add_button("Cancel",gtk::ResponseType::Cancel);dialog.add_button("Replace entire file",gtk::ResponseType::Accept);dialog.set_default_response(gtk::ResponseType::Cancel);
                    let note=gtk::Label::new(Some(&format!("{}\nAll existing content will be replaced. Other settings, comments and imports may be lost. A safety backup is mandatory. Hyprland may reload automatically.",p.display())));note.set_wrap(true);dialog.content_area().append(&note);
                    let view=gtk::TextView::new();view.set_editable(false);view.set_monospace(true);view.buffer().set_text(&format!("--- Current ---\n{}\n--- Replacement ---\n{}",String::from_utf8_lossy(&expected),content));
                    dialog.content_area().append(&gtk::ScrolledWindow::builder().vexpand(true).hexpand(true).child(&view).build());
                    let status=status.clone();let kind=kind.clone();let content=content.clone();
                    dialog.connect_response(move |d,r|{if r==gtk::ResponseType::Accept{status.set_text(&match crate::backup::replace_export(&p,&kind,&content,&expected){Ok(s)=>format!("Replaced file. Safety backup: {}",s.display()),Err(e)=>format!("Replacement failed: {e}")});}d.close();});dialog.present();
                }
            }d.destroy();
        });chooser.show();
    });
    }
    stack.add_titled(&export, Some("export"), "Export");
    {
        let refresh = refresh.clone();
        stack.connect_visible_child_name_notify(move |s| {
            if s.visible_child_name().as_deref() == Some("export") {
                refresh();
            }
        });
    }
    let switcher = gtk::StackSwitcher::new();
    switcher.set_stack(Some(&stack));
    switcher.set_halign(gtk::Align::Center);
    switcher.set_margin_top(12);
    page.append(&switcher);
    page.append(&stack);
    page
}

fn backups_page() -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.set_margin_top(16);
    page.set_margin_bottom(16);
    page.set_margin_start(20);
    page.set_margin_end(20);
    let status = gtk::Label::new(None);
    status.set_wrap(true);
    status.set_xalign(0.0);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("boxed-list");
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .child(&list)
        .build();
    page.append(&status);
    page.append(&scroll);
    let paths = Rc::new(RefCell::new(Vec::<std::path::PathBuf>::new()));
    let checks = Rc::new(RefCell::new(Vec::<gtk::CheckButton>::new()));
    let refresh: Rc<dyn Fn()> = {
        let list = list.clone();
        let status = status.clone();
        let paths = paths.clone();
        let checks = checks.clone();
        Rc::new(move || {
            while let Some(child) = list.first_child() {
                list.remove(&child);
            }
            paths.borrow_mut().clear();
            checks.borrow_mut().clear();
            match crate::backup::list() {
                Ok(files) => {
                    status.set_text(&format!("{} backups", files.len()));
                    for p in &files {
                        let item = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                        let check = gtk::CheckButton::new();
                        check.set_valign(gtk::Align::Center);
                        item.append(&check);
                        checks.borrow_mut().push(check);
                        let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
                        row.set_hexpand(true);
                        row.set_margin_top(8);
                        row.set_margin_bottom(8);
                        row.set_margin_start(12);
                        row.set_margin_end(12);
                        let name = gtk::Label::new(Some(
                            &p.file_name().unwrap_or_default().to_string_lossy(),
                        ));
                        name.set_xalign(0.0);
                        name.set_wrap(true);
                        name.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                        name.set_max_width_chars(45);
                        row.append(&name);
                        let source = std::fs::read(p.with_extension("bak.json"))
                            .ok()
                            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                            .and_then(|v| v.get("source")?.as_str().map(str::to_owned))
                            .unwrap_or_else(|| "Unknown source".into());
                        let size = std::fs::metadata(p)
                            .map(|m| format!("{} bytes", m.len()))
                            .unwrap_or_else(|_| "Unknown size".into());
                        let detail = gtk::Label::new(Some(&format!("{source} · {size}")));
                        detail.set_xalign(0.0);
                        detail.set_wrap(true);
                        detail.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                        detail.set_max_width_chars(45);
                        detail.add_css_class("dim-label");
                        row.append(&detail);
                        item.append(&row);
                        list.append(&item);
                    }
                    *paths.borrow_mut() = files;
                }
                Err(e) => status.set_text(&e.to_string()),
            }
        })
    };
    let actions = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .min_children_per_line(1)
        .max_children_per_line(6)
        .column_spacing(6)
        .row_spacing(6)
        .build();
    let archive = gtk::Button::with_label("Full config archive…");
    let detected = gtk::Button::with_label("Backup monitor files…");
    let create = gtk::Button::with_label("Custom file…");
    let reload = gtk::Button::with_label("Refresh");
    let delete = gtk::Button::with_label("Delete selected…");
    delete.add_css_class("destructive-action");
    let all = gtk::Button::with_label("Select / clear all");
    let restore = gtk::Button::with_label("Restore selected…");
    for b in [
        &detected, &archive, &create, &reload, &all, &restore, &delete,
    ] {
        actions.insert(b, -1);
    }
    page.append(&actions);
    {
        let checks = checks.clone();
        all.connect_clicked(move |_| {
            let checks = checks.borrow();
            let active = !checks.iter().all(|c| c.is_active());
            for c in checks.iter() {
                c.set_active(active);
            }
        });
    }
    {
        let refresh = refresh.clone();
        reload.connect_clicked(move |_| refresh());
    }
    {
        let status = status.clone();
        archive.connect_clicked(move |b|{
        let root=match crate::resolver::discover(){Ok(d)=>d.root,Err(e)=>{status.set_text(&format!("Discovery failed: {e}"));return;}};
        let parent=b.root().and_then(|r|r.downcast::<gtk::Window>().ok());
        let dialog=gtk::MessageDialog::builder().modal(true).text("Archive configuration directory?").secondary_text(format!("{}\nAll files in this directory will be archived, including hidden files. Symlinks are stored without following them. External imports are not included.",root.parent().unwrap_or(&root).display())).build();
        if let Some(p)=parent.as_ref(){dialog.set_transient_for(Some(p));}
        dialog.add_button("Cancel",gtk::ResponseType::Cancel);dialog.add_button("Create archive",gtk::ResponseType::Accept);dialog.set_default_response(gtk::ResponseType::Cancel);
        let status=status.clone();let button=b.clone();
        dialog.connect_response(move |d,r|{
            if r==gtk::ResponseType::Accept{
                let (tx,rx)=std::sync::mpsc::channel();let root=root.clone();
                std::thread::spawn(move ||{let _=tx.send(crate::backup::archive_config(&root));});
                button.set_sensitive(false);status.set_text("Creating configuration archive…");
                let button=button.clone();let status=status.clone();
                gtk::glib::timeout_add_local(std::time::Duration::from_millis(100),move ||{
                    match rx.try_recv(){
                        Ok(result)=>{button.set_sensitive(true);status.set_text(&match result{Ok(p)=>format!("Archive created: {}",p.display()),Err(e)=>format!("Archive failed: {e}")});gtk::glib::ControlFlow::Break},
                        Err(std::sync::mpsc::TryRecvError::Empty)=>gtk::glib::ControlFlow::Continue,
                        Err(_)=>{button.set_sensitive(true);status.set_text("Archive worker disconnected");gtk::glib::ControlFlow::Break}
                    }
                });
            }d.close();
        });dialog.present();
    });
    }
    {
        let refresh = refresh.clone();
        let status = status.clone();
        detected.connect_clicked(move |b|{
        let result=crate::resolver::discover().and_then(|d|{let mut lines=d.report()?;lines.extend(d.warnings.iter().cloned());Ok(lines)});
        let lines=match result{Ok(l)=>l,Err(e)=>{status.set_text(&format!("Discovery failed: {e}"));return;}};
        let files:std::collections::BTreeSet<_>=lines.iter().filter_map(|l|l.strip_prefix("Monitor rule: ")).filter_map(|l|l.rsplit_once(':').map(|(p,_)|std::path::PathBuf::from(p))).collect();
        if files.is_empty(){status.set_text("No monitor files detected");return;}
        let parent=b.root().and_then(|r|r.downcast::<gtk::Window>().ok());
        let dialog=gtk::Dialog::builder().title("Backup detected monitor files").modal(true).default_width(580).build();
        if let Some(p)=parent.as_ref(){dialog.set_transient_for(Some(p));}
        dialog.add_button("Cancel",gtk::ResponseType::Cancel);dialog.add_button("Create backups",gtk::ResponseType::Accept);dialog.set_default_response(gtk::ResponseType::Cancel);
        let area=dialog.content_area();area.set_spacing(8);area.set_margin_top(12);area.set_margin_bottom(12);area.set_margin_start(12);area.set_margin_end(12);
        let note=gtk::Label::new(Some("Select detected files. Discovery may be incomplete; these are not verified effective rules. Original files will not be changed."));note.set_wrap(true);area.append(&note);
        let list=gtk::Box::new(gtk::Orientation::Vertical,8);
        let mut selected=Vec::new();
        for p in files{let c=gtk::CheckButton::with_label(&p.to_string_lossy());c.set_active(true);list.append(&c);selected.push((p,c));}
        let scroll=gtk::ScrolledWindow::builder().min_content_height(120).max_content_height(320).propagate_natural_height(true).child(&list).build();area.append(&scroll);
        let refresh=refresh.clone();let status=status.clone();
        dialog.connect_response(move |d,r|{
            if r==gtk::ResponseType::Accept{
                let mut count=0;let mut errors=Vec::new();
                for (p,c) in &selected{if c.is_active(){match crate::backup::create(p){Ok(_)=>count+=1,Err(e)=>errors.push(format!("{}: {e}",p.display()))}}}
                refresh();status.set_text(&format!("Created {count} backups. {}",errors.join("\n")));
            }d.close();
        });dialog.present();
    });
    }
    {
        let refresh = refresh.clone();
        let status = status.clone();
        create.connect_clicked(move |b| {
            let parent = b.root().and_then(|r| r.downcast::<gtk::Window>().ok());
            let dialog = gtk::FileChooserNative::new(
                Some("Choose configuration file"),
                parent.as_ref(),
                gtk::FileChooserAction::Open,
                Some("Create backup"),
                Some("Cancel"),
            );
            let refresh = refresh.clone();
            let status = status.clone();
            dialog.connect_response(move |d, response| {
                if response == gtk::ResponseType::Accept {
                    match d.file().and_then(|f| f.path()) {
                        Some(p) => match crate::backup::create(&p) {
                            Ok(_) => refresh(),
                            Err(e) => status.set_text(&e.to_string()),
                        },
                        None => status.set_text("Choose a local file"),
                    }
                }
                d.destroy();
            });
            dialog.show();
        });
    }
    {
        let checks = checks.clone();
        let paths = paths.clone();
        let refresh = refresh.clone();
        let status = status.clone();
        restore.connect_clicked(move |b|{
        let names:Vec<String>=checks.borrow().iter().enumerate().filter(|(_,c)|c.is_active()).filter_map(|(i,_)|paths.borrow().get(i).and_then(|p|p.file_name()?.to_str().map(str::to_owned))).collect();
        if names.is_empty(){status.set_text("Select backups first");return;}
        let mut sources=std::collections::BTreeSet::new();
        let mut preview=String::new();
        for n in &names{
            let (backup,source)=match crate::backup::restore_source(n){Ok(v)=>v,Err(e)=>{status.set_text(&format!("{n}: {e}"));return;}};
            if !sources.insert(source.clone()){status.set_text("Select only one backup per original file");return;}
            let current=match std::fs::read(&source){Ok(v)=>v,Err(e)=>{status.set_text(&e.to_string());return;}};
            let saved=match std::fs::read(&backup){Ok(v)=>v,Err(e)=>{status.set_text(&e.to_string());return;}};
            preview.push_str(&format!("{} → {}\n{}\n--- Current ---\n{}\n--- Backup ---\n{}\n\n",n,source.display(),if current==saved{"Identical"}else{"Different"},String::from_utf8_lossy(&current),String::from_utf8_lossy(&saved)));
        }
        let parent=b.root().and_then(|r|r.downcast::<gtk::Window>().ok());
        let dialog=gtk::Dialog::builder().title("Restore selected backups").modal(true).default_width(720).default_height(500).build();
        if let Some(p)=parent.as_ref(){dialog.set_transient_for(Some(p));}
        dialog.add_button("Cancel",gtk::ResponseType::Cancel);dialog.add_button("Restore",gtk::ResponseType::Accept);dialog.set_default_response(gtk::ResponseType::Cancel);
        let area=dialog.content_area();area.set_spacing(8);
        let note=gtk::Label::new(Some("Original files will be replaced after creating safety backups. Hyprland may automatically reload. Multiple files are restored individually."));note.set_wrap(true);area.append(&note);
        let view=gtk::TextView::new();view.set_editable(false);view.set_monospace(true);view.buffer().set_text(&preview);
        let scroll=gtk::ScrolledWindow::builder().vexpand(true).hexpand(true).child(&view).build();area.append(&scroll);
        let refresh=refresh.clone();let status=status.clone();
        dialog.connect_response(move |d,r|{
            if r==gtk::ResponseType::Accept{
                let mut count=0;let mut error=String::new();
                for n in &names{match crate::backup::restore(n){Ok(_)=>count+=1,Err(e)=>{error=format!("{n}: {e}");break;}}}
                refresh();status.set_text(&format!("Restored {count}/{} files. {error}",names.len()));
            }d.close();
        });dialog.present();
    });
    }
    {
        let checks = checks.clone();
        let paths = paths.clone();
        let refresh = refresh.clone();
        let status = status.clone();
        delete.connect_clicked(move |b| {
            let names: Vec<String> = checks
                .borrow()
                .iter()
                .enumerate()
                .filter(|(_, c)| c.is_active())
                .filter_map(|(i, _)| {
                    paths
                        .borrow()
                        .get(i)
                        .and_then(|p| p.file_name()?.to_str().map(str::to_owned))
                })
                .collect();
            if names.is_empty() {
                status.set_text("Select backups first");
                return;
            }
            let parent = b.root().and_then(|r| r.downcast::<gtk::Window>().ok());
            let dialog = gtk::MessageDialog::builder()
                .modal(true)
                .text(format!("Delete {} selected backups?", names.len()))
                .secondary_text("Original configuration files will not be changed.")
                .build();
            if let Some(parent) = parent.as_ref() {
                dialog.set_transient_for(Some(parent));
            }
            dialog.add_button("Cancel", gtk::ResponseType::Cancel);
            dialog.add_button("Delete", gtk::ResponseType::Accept);
            dialog.set_default_response(gtk::ResponseType::Cancel);
            let refresh = refresh.clone();
            let status = status.clone();
            dialog.connect_response(move |d, response| {
                if response == gtk::ResponseType::Accept {
                    let errors: Vec<_> = names
                        .iter()
                        .filter_map(|n| crate::backup::delete(n).err().map(|e| format!("{n}: {e}")))
                        .collect();
                    refresh();
                    if !errors.is_empty() {
                        status.set_text(&errors.join("\n"));
                    }
                }
                d.close();
            });
            dialog.present();
        });
    }
    refresh();
    page
}

fn archives_page() -> (gtk::Box, Rc<dyn Fn()>) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    page.set_margin_top(16);
    page.set_margin_bottom(16);
    page.set_margin_start(16);
    page.set_margin_end(16);
    let status = gtk::Label::new(None);
    status.set_wrap(true);
    status.set_xalign(0.0);
    page.append(&status);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .child(&list)
        .build();
    page.append(&scroll);
    let paths = Rc::new(RefCell::new(Vec::<std::path::PathBuf>::new()));
    let refresh: Rc<dyn Fn()> = {
        let paths = paths.clone();
        let list = list.clone();
        let status = status.clone();
        Rc::new(move || {
            while let Some(c) = list.first_child() {
                list.remove(&c);
            }
            paths.borrow_mut().clear();
            let result = (|| -> std::io::Result<Vec<std::path::PathBuf>> {
                let dir = crate::backup::directory()?.join("archives");
                let entries = match std::fs::read_dir(dir) {
                    Ok(v) => v,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
                    Err(e) => return Err(e),
                };
                let mut files = Vec::new();
                for e in entries {
                    let e = e?;
                    if e.file_type()?.is_file()
                        && e.file_name().to_string_lossy().ends_with(".tar.gz")
                    {
                        files.push(e.path());
                    }
                }
                files.sort();
                files.reverse();
                Ok(files)
            })();
            match result {
                Ok(files) => {
                    status.set_text(&format!("{} configuration archives", files.len()));
                    for p in &files {
                        let label = gtk::Label::new(Some(&format!(
                            "{}\n{} bytes",
                            p.file_name().unwrap_or_default().to_string_lossy(),
                            std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
                        )));
                        label.set_xalign(0.0);
                        label.set_wrap(true);
                        label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                        label.set_margin_top(8);
                        label.set_margin_bottom(8);
                        list.append(&label);
                    }
                    *paths.borrow_mut() = files;
                }
                Err(e) => status.set_text(&e.to_string()),
            }
        })
    };
    let actions = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .min_children_per_line(1)
        .max_children_per_line(3)
        .column_spacing(8)
        .row_spacing(4)
        .build();
    let reload = gtk::Button::with_label("Refresh");
    let view = gtk::Button::with_label("View contents…");
    let delete = gtk::Button::with_label("Delete archive…");
    delete.add_css_class("destructive-action");
    for b in [&reload, &view, &delete] {
        actions.insert(b, -1);
    }
    page.append(&actions);
    {
        let refresh = refresh.clone();
        reload.connect_clicked(move |_| refresh());
    }
    {
        let paths = paths.clone();
        let list = list.clone();
        let status = status.clone();
        view.connect_clicked(move |b| {
            let Some(p) = list
                .selected_row()
                .and_then(|r| paths.borrow().get(r.index() as usize).cloned())
            else {
                status.set_text("Select an archive first");
                return;
            };
            let dialog = gtk::Dialog::builder()
                .title("Archive contents")
                .modal(true)
                .default_width(650)
                .default_height(420)
                .build();
            if let Some(parent) = b.root().and_then(|r| r.downcast::<gtk::Window>().ok()) {
                dialog.set_transient_for(Some(&parent));
            }
            dialog.add_button("Close", gtk::ResponseType::Close);
            dialog.connect_response(|d, _| d.close());
            let text = gtk::TextView::new();
            text.set_editable(false);
            text.set_monospace(true);
            text.buffer().set_text("Reading archive…");
            dialog.content_area().append(
                &gtk::ScrolledWindow::builder()
                    .vexpand(true)
                    .hexpand(true)
                    .child(&text)
                    .build(),
            );
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let result = std::process::Command::new("tar")
                    .arg("-tzf")
                    .arg(p)
                    .output()
                    .map(|o| {
                        if o.status.success() {
                            String::from_utf8_lossy(&o.stdout).into_owned()
                        } else {
                            String::from_utf8_lossy(&o.stderr).into_owned()
                        }
                    })
                    .unwrap_or_else(|e| e.to_string());
                let _ = tx.send(result);
            });
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
                match rx.try_recv() {
                    Ok(v) => {
                        text.buffer().set_text(&v);
                        gtk::glib::ControlFlow::Break
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                    Err(_) => gtk::glib::ControlFlow::Break,
                }
            });
            dialog.present();
        });
    }
    {
        let paths = paths.clone();
        let list = list.clone();
        let status = status.clone();
        let refresh = refresh.clone();
        delete.connect_clicked(move |b| {
            let Some(p) = list
                .selected_row()
                .and_then(|r| paths.borrow().get(r.index() as usize).cloned())
            else {
                status.set_text("Select an archive first");
                return;
            };
            let dialog = gtk::MessageDialog::builder()
                .modal(true)
                .text("Delete selected archive?")
                .secondary_text(p.to_string_lossy().as_ref())
                .build();
            if let Some(parent) = b.root().and_then(|r| r.downcast::<gtk::Window>().ok()) {
                dialog.set_transient_for(Some(&parent));
            }
            dialog.add_button("Cancel", gtk::ResponseType::Cancel);
            dialog.add_button("Delete", gtk::ResponseType::Accept);
            dialog.set_default_response(gtk::ResponseType::Cancel);
            let refresh = refresh.clone();
            let status = status.clone();
            dialog.connect_response(move |d, r| {
                if r == gtk::ResponseType::Accept {
                    match std::fs::remove_file(&p) {
                        Ok(()) => refresh(),
                        Err(e) => status.set_text(&e.to_string()),
                    }
                }
                d.close();
            });
            dialog.present();
        });
    }
    refresh();
    (page, refresh)
}
