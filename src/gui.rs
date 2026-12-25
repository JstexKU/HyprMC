use gtk::prelude::*;
use super::Monitor;
use std::{rc::Rc, cell::{RefCell, Cell}};

pub fn launch(monitors: Vec<Monitor>) {
    let monitors = Rc::new(RefCell::new(monitors));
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
            let borrowed = data.borrow();
            let active: Vec<_> = borrowed.iter().filter(|m| !m.disabled && m.scale > 0.0).collect();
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
        let selected = Rc::new(Cell::new(0usize));
        let picker = gtk::ComboBoxText::new();
        for m in monitors.borrow().iter() { picker.append_text(&m.name); }
        picker.set_active(Some(0));
        root.append(&picker);
        let rotation = gtk::ComboBoxText::new();
        for name in ["0°","90°","180°","270°","Flipped","Flipped 90°","Flipped 180°","Flipped 270°"] { rotation.append_text(name); }
        root.append(&rotation);
        let modes = gtk::ComboBoxText::new();
        root.append(&modes);
        let syncing = Rc::new(Cell::new(false));
        let refresh: Rc<dyn Fn()> = {
            let data=monitors.clone(); let selected=selected.clone(); let rotation=rotation.clone(); let modes=modes.clone(); let syncing=syncing.clone();
            Rc::new(move || {
                syncing.set(true);
                modes.remove_all();
                if let Some(m)=data.borrow().get(selected.get()) {
                    rotation.set_active(Some(m.transform as u32));
                    let mut unique=std::collections::HashSet::new();
                    for mode in &m.available_modes {
                        if unique.insert(mode) { modes.append(Some(mode),mode); }
                    }
                    let current=m.available_modes.iter().filter_map(|s| parse_mode(s).map(|v|(s,v))).filter(|(_,v)|v.0==m.width && v.1==m.height).min_by(|a,b|(a.1.2-m.refresh_rate).abs().total_cmp(&(b.1.2-m.refresh_rate).abs()));
                    if let Some((id,_))=current { modes.set_active_id(Some(id)); }
                }
                syncing.set(false);
            })
        };
        { let selected=selected.clone(); let refresh=refresh.clone();
          picker.connect_changed(move |p| { if let Some(i)=p.active() { selected.set(i as usize); refresh(); } }); }
        { let data=monitors.clone(); let selected=selected.clone(); let canvas=canvas.clone(); let syncing=syncing.clone();
          rotation.connect_changed(move |r| {
            if syncing.get() { return; }
            if let Some(t)=r.active() {
                if let Some(m)=data.borrow_mut().get_mut(selected.get()) {
                    let old=m.logical_size().1; m.transform=t as u8;
                    m.y+=(old-m.logical_size().1).round() as i32;
                }
                canvas.queue_draw();
            }
          }); }
        { let data=monitors.clone(); let selected=selected.clone(); let canvas=canvas.clone(); let syncing=syncing.clone();
          modes.connect_changed(move |p| {
            if syncing.get() { return; }
            if let Some((w,h,hz))=p.active_id().and_then(|s|parse_mode(s.as_str())) {
                if let Some(m)=data.borrow_mut().get_mut(selected.get()) {
                    let old=m.logical_size().1; m.width=w; m.height=h; m.refresh_rate=hz;
                    m.y+=(old-m.logical_size().1).round() as i32;
                }
                canvas.queue_draw();
            }
          }); }
        refresh();
        for m in monitors.borrow().iter() {
            let label = gtk::Label::new(Some(&format!("{} — {} × {} @ {:.2} Hz · {}, {} · scale {}",m.name,m.width,m.height,m.refresh_rate,m.x,m.y,m.scale)));
            label.set_xalign(0.0);
            root.append(&label);
        }
        root.append(&gtk::Label::new(Some("Preview only — changes are not applied to Hyprland")));
        let window = gtk::ApplicationWindow::builder().application(app).title("HyprMC").default_width(800).default_height(500).child(&root).build();
        window.present();
    });
    app.run_with_args::<&str>(&[]);
}

fn parse_mode(s: &str) -> Option<(u32,u32,f64)> {
    let (size,hz)=s.split_once('@')?;
    let (w,h)=size.split_once('x')?;
    Some((w.parse().ok()?,h.parse().ok()?,hz.trim_end_matches("Hz").parse().ok()?))
}
