//! Vorbild: test/zoom-panel.test.js (frueherer Panel-Zoom; zoom:panel-in/-out gelten jetzt
//! wie der Bereichs-Zoom, siehe src/modules/zoom.js). Nur Tests gegen zoom_model.

#[cfg(test)]
mod tests {
    use crate::zoom_model::{clamp_zoom, step_zoom, MAX_ZOOM, MIN_ZOOM, ZOOM_STEP};

    #[test]
    fn grenzen_und_schritt() {
        assert_eq!((MIN_ZOOM, MAX_ZOOM, ZOOM_STEP), (50, 200, 10));
    }
    #[test]
    fn panel_zoom_in_erhoeht_um_step() {
        assert_eq!(step_zoom(100.0, 1.0), 110);
        assert_eq!(step_zoom(190.0, 1.0), 200);
    }
    #[test]
    fn panel_zoom_out_verringert_um_step() {
        assert_eq!(step_zoom(100.0, -1.0), 90);
        assert_eq!(step_zoom(60.0, -1.0), 50);
    }
    #[test]
    fn clamp_unter_50() {
        assert_eq!(clamp_zoom(30.0), 50);
        assert_eq!(clamp_zoom(0.0), 50);
    }
    #[test]
    fn clamp_ueber_200() {
        assert_eq!(clamp_zoom(250.0), 200);
        assert_eq!(clamp_zoom(201.0), 200);
    }
    #[test]
    fn clamp_gueltige_werte() {
        assert_eq!(clamp_zoom(100.0), 100);
        assert_eq!(clamp_zoom(50.0), 50);
        assert_eq!(clamp_zoom(200.0), 200);
    }
}
