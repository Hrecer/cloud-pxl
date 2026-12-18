use cloud_pxl_doc::Tool;

#[test]
fn tool_names_are_canonical() {
    assert_eq!(Tool::Brush.name(), "brush");
    assert_eq!(Tool::Eraser.name(), "eraser");
    assert_eq!(Tool::Fill.name(), "fill");
    assert_eq!(Tool::Picker.name(), "picker");
    assert_eq!(Tool::Select.name(), "select");
    assert_eq!(Tool::Wand.name(), "wand");
    assert_eq!(Tool::Lasso.name(), "lasso");
}

#[test]
fn new_document_defaults() {
    let doc = cloud_pxl_doc::Document::new(16, 16, "图层");
    assert_eq!((doc.width, doc.height), (16, 16));
    assert_eq!(doc.layers.len(), 1);
    assert_eq!(doc.active_layer, 0);
    assert_eq!(doc.tool, Tool::Brush);
    assert!(!doc.dirty);
    assert_eq!(doc.zoom, 8);
    let layer = &doc.layers[0];
    assert_eq!(layer.name, "图层 1");
    assert_eq!((layer.width, layer.height), (16, 16));
    assert_eq!(layer.opacity, 255);
    assert!(layer.visible);
    assert!(layer.pixels.iter().all(|&p| p == 0));
}

#[test]
fn new_document_clamps_to_4096() {
    let doc = cloud_pxl_doc::Document::new(9999, 0, "图层");
    assert_eq!((doc.width, doc.height), (4096, 1));
}

#[test]
fn argb_packing() {
    // R = bits 23:16, G = bits 15:8, B = bits 7:0, A = 31:24
    let packed = cloud_pxl_doc::rgba_bytes_to_argb(0x12, 0x34, 0x56, 0x78);
    assert_eq!(packed, 0x7812_3456);
    assert_eq!(cloud_pxl_doc::argb_to_rgba_bytes(packed), [0x12, 0x34, 0x56, 0x78]);
}
