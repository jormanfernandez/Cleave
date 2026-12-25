use std::process::Command;

pub(super) fn decode(cmd: &mut Command, direct: bool) {
    if direct {
        cmd.args(["-hwaccel", "qsv", "-hwaccel_output_format", "qsv"]);
    } else {
        cmd.args([
            "-init_hw_device",
            "d3d11va=cleave:,vendor_id=0x8086",
            "-hwaccel",
            "d3d11va",
            "-hwaccel_device",
            "cleave",
        ]);
    }
}

pub(super) fn encode(cmd: &mut Command, codec: &str, quality: bool) {
    // QSV picks VBR from distinct target and peak bitrates.
    cmd.args([
        "-c:v",
        &format!("{codec}_qsv"),
        "-preset",
        if quality { "slow" } else { "medium" },
    ]);
}

pub(super) fn scale(w: u32, h: u32) -> String {
    format!("scale_qsv=w={w}:h={h}:format=nv12,setsar=1")
}

pub(super) fn optimize(cmd: &mut Command, codec: &str) {
    let flag = if codec == "h264" {
        "-look_ahead"
    } else {
        "-extbrc"
    };
    cmd.args([flag, "1", "-look_ahead_depth", "16"]);
}
