use std::process::Command;

pub(super) fn decode(cmd: &mut Command, direct: bool) {
    // Pick AMD even when Windows also exposes an integrated adapter.
    cmd.args([
        "-init_hw_device",
        "d3d11va=cleave:,vendor_id=0x1002",
        "-hwaccel",
        "d3d11va",
        "-hwaccel_device",
        "cleave",
    ]);
    if direct {
        // D3D11VA and AMF retain frames concurrently. 24 surfaces ran out in
        // sustained 4K60 AV1, 34 additional surfaces bring that pool to 48.
        cmd.args(["-hwaccel_output_format", "d3d11", "-extra_hw_frames", "34"]);
    }
}

pub(super) fn encode(cmd: &mut Command, codec: &str, quality: bool) {
    cmd.args([
        "-c:v",
        &format!("{codec}_amf"),
        "-quality",
        if quality { "quality" } else { "balanced" },
        "-rc",
        "vbr_peak",
    ]);
}

pub(super) fn scale(w: u32, h: u32) -> String {
    format!("vpp_amf=w={w}:h={h}:scale_type=bicubic,setsar=1")
}

pub(super) fn optimize(cmd: &mut Command, (width, height): (u32, u32)) {
    // On RX 9070 XT, assisted rate control severely undershot the target on
    // 4K60 HEVC/AV1 direct surfaces. Use regular peak VBR above 1080p.
    let preencode = width.max(height) <= 1920 && width.min(height) <= 1080;
    cmd.args(["-preencode", if preencode { "true" } else { "false" }]);
}
