use crate::flags::models::{Flag, FlagCategory, FlagSet};

/// يُعيد مجموعة Aikar's Flags الكاملة
/// المصدر: https://aikar.co/2018/07/02/tuning-the-jvm-g1gc-garbage-collector-flags-for-minecraft/
pub fn aikars_flags() -> FlagSet {
    let mut flags: Vec<Flag> = [
        ("-XX:+UseG1GC",                        None,             "Use G1 Garbage Collector"),
        ("-XX:+ParallelRefProcEnabled",          None,             "Parallel reference processing"),
        ("-XX:MaxGCPauseMillis",                 Some("=200"),     "Max GC pause target 200ms"),
        ("-XX:+UnlockExperimentalVMOptions",     None,             "Unlock experimental options"),
        ("-XX:+DisableExplicitGC",               None,             "Disable System.gc() calls"),
        ("-XX:+AlwaysPreTouch",                  None,             "Pre-touch heap pages at startup"),
        ("-XX:G1NewSizePercent",                 Some("=30"),      "G1 new generation minimum"),
        ("-XX:G1MaxNewSizePercent",              Some("=40"),      "G1 new generation maximum"),
        ("-XX:G1HeapRegionSize",                 Some("=8M"),      "G1 heap region size"),
        ("-XX:G1ReservePercent",                 Some("=20"),      "G1 heap reserve"),
        ("-XX:G1HeapWastePercent",               Some("=5"),       "Allowed heap waste"),
        ("-XX:G1MixedGCCountTarget",             Some("=4"),       "Mixed GC count target"),
        ("-XX:InitiatingHeapOccupancyPercent",   Some("=15"),      "IHOP threshold"),
        ("-XX:G1MixedGCLiveThresholdPercent",    Some("=90"),      "Mixed GC live threshold"),
        ("-XX:G1RSetUpdatingPauseTimePercent",   Some("=5"),       "RSet update pause time"),
        ("-XX:SurvivorRatio",                    Some("=32"),      "Survivor ratio"),
        ("-XX:+PerfDisableSharedMem",            None,             "Disable perf shared memory"),
        ("-XX:MaxTenuringThreshold",             Some("=1"),       "Max tenuring threshold"),
        ("-Dusing.aikars.flags",                 Some("=https://mcflags.emc.gs"), "Aikar's flag marker"),
        ("-Daikars.new.flags",                   Some("=true"),    "New flags marker"),
    ]
    .iter()
    .map(|(key, val, desc)| {
        let mut f = Flag::new(
            FlagCategory::Optimization,
            *key,
            val.map(|v| v.to_string()),
            *desc,
        );
        f.is_preset = true;
        f
    })
    .collect();

    // فلاغ GC كـ GarbageCollector category
    if let Some(f) = flags.first_mut() {
        f.category = FlagCategory::GarbageCollector;
    }

    FlagSet::new("Aikar's Flags (G1GC)", flags)
}

/// مجموعة فلاغات ZGC للسيرفرات الحديثة (Java 17+)
pub fn zgc_flags() -> FlagSet {
    let flags: Vec<Flag> = [
        ("-XX:+UseZGC",                      None,         "Use ZGC (Java 15+ stable)"),
        ("-XX:+ZGenerational",               None,         "Generational ZGC (Java 21+)"),
        ("-XX:+UnlockExperimentalVMOptions", None,         "Unlock experimental options"),
        ("-XX:+AlwaysPreTouch",              None,         "Pre-touch heap at startup"),
        ("-XX:+DisableExplicitGC",           None,         "Disable System.gc()"),
        ("-XX:+PerfDisableSharedMem",        None,         "Disable perf shared memory"),
        ("-Xlog:gc",                          Some(":gc.log::filecount=5,filesize=10m"),
                                                           "Log GC to rotating file"),
    ]
    .iter()
    .map(|(key, val, desc)| {
        let mut f = Flag::new(
            FlagCategory::GarbageCollector,
            *key,
            val.map(|v| v.to_string()),
            *desc,
        );
        f.is_preset = true;
        f
    })
    .collect();

    FlagSet::new("ZGC Flags (Java 21+)", flags)
}

/// فلاغات أساسية للإنتاج (مستقلة عن نوع GC)
pub fn production_flags() -> FlagSet {
    let flags: Vec<Flag> = [
        ("-server",                  None,    "Enable server JVM mode"),
        ("-XX:+UseStringDeduplication", None, "Deduplicate String objects"),
        ("-XX:+OptimizeStringConcat", None,   "Optimize string concatenation"),
        ("-XX:+UseCompressedOops",   None,    "Compressed object pointers"),
        ("-Djava.net.preferIPv4Stack", Some("=true"), "Prefer IPv4 networking"),
    ]
    .iter()
    .map(|(key, val, desc)| {
        let mut f = Flag::new(
            FlagCategory::Optimization,
            *key,
            val.map(|v| v.to_string()),
            *desc,
        );
        f.is_preset = true;
        f
    })
    .collect();

    FlagSet::new("Production Flags", flags)
}
