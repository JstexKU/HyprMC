use gtk::prelude::*;
use super::Monitor;
use std::rc::Rc;

pub fn launch(monitors: Vec<Monitor>) {
    let monitors = Rc::new(monitors);
    let app = gtk::Application::builder().application_id("io.github.JstexKU.HyprMC").build();
    app.connect_activate(move |app| {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
        root.set_margin_top(16);
        root.set_margin_bottom(16);
        root.set_margin_start(16);
        root.set_margin_end(16);
        let heading = gtk::Label::new(Some("Monitor arrangement"));
        heading.add_css_class("title-1");
        root.append(&heading);
        let canvas = gtk::DrawingArea::builder().content_width(720).content_height(320).hexpand(true).vexpand(true).build();
        let data = monitors.clone();
        canvas.set_draw_func(move |_, cr, width, height| {
            let active: Vec<_> = data.iter().filter(|m| !m.disabled && m.scale > 0.0).collect();
            if active.is_empty() { return; }
            let left = active.iter().map(|m| m.x as f64).fold(f64::INFINITY, f64::min);
            let top = active.iter().map(|m| m.y as f64).fold(f64::INFINITY, f64::min);
            let right = active.iter().map(|m| m.x as f64 + m.logical_size().0).fold(f64::NEG_INFINITY, f64::max);
            let bottom = active.iter().map(|m| m.y as f64 + m.logical_size().1).fold(f64::NEG_INFINITY, f64::max);
            let s = ((width as f64 - 32.0)/(right-left)).min((height as f64-32.0)/(bottom-top));
            if !s.is_finite() || s <= 0.0 { return; }
            for m in active {
                let (w,h) = m.logical_size();
                let x = (width as f64-(right-left)*s)/2.0+(m.x as f64-left)*s;
                let y = (height as f64-(bottom-top)*s)/2.0+(m.y as f64-top)*s;
                cr.rectangle(x,y,w*s,h*s);
                cr.set_source_rgb(0.13,0.28,0.34);
                let _ = cr.fill_preserve();
                cr.set_source_rgb(0.25,0.75,0.85);
                let _ = cr.stroke();
                cr.set_source_rgb(1.0,1.0,1.0);
                cr.set_font_size(14.0);
                cr.move_to(x+8.0,y+22.0);
                let _ = cr.show_text(&m.name);
            }
        });
        root.append(&canvas);
        for m in monitors.iter() {
            let label = gtk::Label::new(Some(&format!("{} — {} × {} @ {:.2} Hz · {}, {} · scale {}",m.name,m.width,m.height,m.refresh_rate,m.x,m.y,m.scale)));
            label.set_xalign(0.0);
            root.append(&label);
        }
        root.append(&gtk::Label::new(Some("Read-only preview — editing is not enabled yet")));
        let window = gtk::ApplicationWindow::builder().application(app).title("HyprMC").default_width(800).default_height(500).child(&root).build();
        window.present();
    });
    app.run_with_args::<&str>(&[]);
}
