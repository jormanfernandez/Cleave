use std::process::Command;

pub(super) fn decode(cmd: &mut Command, direct: bool) {
    // Request system-memory NV12 from NVDEC when software filters need it.
    cmd.args([
        "-hwaccel",
        "cuda",
        "-hwaccel_output_format",
        if direct { "cuda" } else { "nv12" },
    ]);
}

pub(super) fn encode(cmd: &mut Command, codec: &str, quality: bool) {
    cmd.args([
        "-c:v",
        &format!("{codec}_nvenc"),
        "-preset",
        if quality { "p6" } else { "p4" },
        "-tune",
        "hq",
        "-rc",
        "vbr",
    ]);
}

pub(super) fn scale(w: u32, h: u32) -> String {
    format!("scale_cuda=w={w}:h={h}:interp_algo=bicubic,setsar=1")
}

pub(super) fn optimize(cmd: &mut Command) {
    cmd.args([
        "-multipass",
        "fullres",
        "-rc-lookahead",
        "16",
        "-spatial-aq",
        "1",
    ]);
}
