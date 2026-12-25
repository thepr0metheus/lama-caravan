//! How many cells of Basalt's experts map a cell has and how many of them lie in its model file, as its scout says it and as the machine's record keeps it (#661).

use serde_json::{Value, json};

/// The pair a scout of 2.76.0 and newer says of a Basalt cell (`expertCells`, `expertCellsOnDisk`, from `experts_map.tier` of the engine), kept as one object
/// `{total, onDisk}`, or `null`. A cell is one sampled expert of the engine's map (640 of a 24576-expert model), so the pair is a sample's share, and it moves
/// with the length of the request: it is a figure of the moment, never a fact of the build.
pub struct ExpertCells;

impl ExpertCells {
    /// The pair a scout said, kept; `null` where it said none, said one of the two, or said what is no count: a map with no cell, more cells in the file than
    /// the map has, a number with a fraction or a sign, a word. «None on the disk» is the pair `{total: 640, onDisk: 0}` and nothing less than that.
    pub fn kept(total: Option<&Value>, on_disk: Option<&Value>) -> Value {
        let (Some(total), Some(on_disk)) = (total.and_then(Value::as_u64), on_disk.and_then(Value::as_u64)) else {
            return Value::Null;
        };
        if total == 0 || on_disk > total {
            return Value::Null;
        }
        json!({"total": total, "onDisk": on_disk})
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    /// A scout is a program on somebody's machine, and what it says lands on every drawing of the cell: the pair is kept when it is a count of
    /// a map that has cells, and a nought of «on the disk» is kept as the nought it was told as.
    #[test]
    fn a_pair_that_is_a_count_is_kept_and_nothing_else() {
        let kept = |total: Value, on_disk: Value| ExpertCells::kept(Some(&total), Some(&on_disk));
        assert_eq!(kept(json!(640), json!(0)), json!({"total": 640, "onDisk": 0}), "a measured nought stays a nought");
        assert_eq!(kept(json!(640), json!(30)), json!({"total": 640, "onDisk": 30}));
        assert_eq!(kept(json!(640), json!(640)), json!({"total": 640, "onDisk": 640}), "every cell in the file is a count");
        for (total, on_disk) in [
            (json!(0), json!(0)),
            (json!(640), json!(641)),
            (json!(640), json!(-1)),
            (json!(-640), json!(0)),
            (json!(640.5), json!(3)),
            (json!(640), json!(3.5)),
            (json!("640"), json!("30")),
            (json!(true), json!(false)),
            (json!(null), json!(null)),
            (json!([640]), json!({"n": 30})),
        ] {
            assert_eq!(kept(total.clone(), on_disk.clone()), Value::Null, "negative: {total} of {on_disk}");
        }
        assert_eq!(ExpertCells::kept(Some(&json!(640)), None), Value::Null, "one of the two is none of them");
        assert_eq!(ExpertCells::kept(None, Some(&json!(30))), Value::Null);
        assert_eq!(ExpertCells::kept(None, None), Value::Null, "a server of another engine says none");
    }
}
