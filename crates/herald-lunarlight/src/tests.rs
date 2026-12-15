use super::*;

#[test]
fn a_stored_value_crosses_either_way_whole() {
    let heralds = Stamped {
        value: b"value".to_vec(),
        versionstamp: Versionstamp("v1".to_owned()),
    };
    let lunarlights = lunarlight_store::Stamped {
        value: b"value".to_vec(),
        versionstamp: lunarlight_store::Versionstamp("v1".to_owned()),
    };
    assert_eq!(stamped_to_lunarlight(heralds.clone()), lunarlights);
    assert_eq!(stamped_to_herald(lunarlights), heralds);
    assert_eq!(
        versionstamp_to_lunarlight(Versionstamp("v2".to_owned())),
        lunarlight_store::Versionstamp("v2".to_owned())
    );
    assert_eq!(
        versionstamp_to_herald(lunarlight_store::Versionstamp("v2".to_owned())),
        Versionstamp("v2".to_owned())
    );
}

#[test]
fn a_pair_crosses_either_way_whole() {
    let key = vec!["herald".to_owned(), "a".to_owned()];
    let heralds = Pair {
        key: key.clone(),
        value: b"value".to_vec(),
    };
    let lunarlights = lunarlight_store::Pair {
        key,
        value: b"value".to_vec(),
    };
    assert_eq!(pair_to_lunarlight(heralds.clone()), lunarlights);
    assert_eq!(pair_to_herald(lunarlights), heralds);
}

fn values() -> [(Value, lunarlight_store::Value); 3] {
    [
        (Value::Null, lunarlight_store::Value::Null),
        (Value::Integer(-7), lunarlight_store::Value::Integer(-7)),
        (
            Value::Text("text".to_owned()),
            lunarlight_store::Value::Text("text".to_owned()),
        ),
    ]
}

#[test]
fn each_value_herald_holds_crosses_either_way_and_bytes_do_not() {
    for (heralds, lunarlights) in values() {
        assert_eq!(value_to_lunarlight(heralds.clone()), lunarlights);
        assert_eq!(value_to_herald(lunarlights), Ok(heralds));
    }
    assert_eq!(
        value_to_herald(lunarlight_store::Value::Bytes(b"b".to_vec())),
        Err(Unbridged::Bytes)
    );
}

#[test]
fn what_a_statement_answers_with_crosses_either_way() {
    for (heralds, lunarlights) in [
        (Answers::Rows, lunarlight_store::Answers::Rows),
        (Answers::Changes, lunarlight_store::Answers::Changes),
    ] {
        assert_eq!(answers_to_lunarlight(heralds), lunarlights);
        assert_eq!(answers_to_herald(lunarlights), heralds);
    }
}

#[test]
fn a_statement_crosses_either_way_its_sql_as_it_is() {
    let sql = "SELECT a FROM t WHERE b = ?1; SELECT c FROM t";
    let (heralds, lunarlights): (Vec<Value>, Vec<lunarlight_store::Value>) =
        values().into_iter().unzip();
    let herald_statement = Statement::change(sql, heralds);
    let lunarlight_statement = lunarlight_store::Statement::change(sql, lunarlights);
    assert_eq!(
        statement_to_lunarlight(herald_statement.clone()),
        lunarlight_statement
    );
    assert_eq!(
        statement_to_herald(lunarlight_statement),
        Ok(herald_statement)
    );
    let bound = lunarlight_store::Statement::query(
        sql,
        vec![lunarlight_store::Value::Bytes(b"b".to_vec())],
    );
    assert_eq!(statement_to_herald(bound), Err(Unbridged::Bytes));
}

#[test]
fn an_answer_crosses_either_way_whole() {
    let (heralds, lunarlights): (Vec<Value>, Vec<lunarlight_store::Value>) =
        values().into_iter().unzip();
    let changed = Changed {
        rows: vec![heralds.clone(), heralds],
        changed: 3,
    };
    let answer = lunarlight_store::Answer {
        rows: vec![lunarlights.clone(), lunarlights],
        changed: 3,
    };
    assert_eq!(changed_to_lunarlight(changed.clone()), answer);
    assert_eq!(answer_to_herald(answer), Ok(changed));
    let bytes = lunarlight_store::Answer::rows(vec![
        vec![lunarlight_store::Value::Null],
        vec![lunarlight_store::Value::Bytes(b"b".to_vec())],
    ]);
    assert_eq!(answer_to_herald(bytes), Err(Unbridged::Bytes));
}

#[test]
fn how_parameters_are_named_crosses_either_way_as_the_dialect_that_names_them_so() {
    for (heralds, lunarlights) in [
        (Parameters::Question, lunarlight_store::Dialect::Sqlite),
        (Parameters::Dollar, lunarlight_store::Dialect::Postgres),
    ] {
        assert_eq!(parameters_to_lunarlight(heralds), lunarlights);
        assert_eq!(dialect_to_herald(lunarlights), heralds);
        for place in [1_u8, 12] {
            assert_eq!(heralds.at(place), lunarlights.at(usize::from(place)));
        }
    }
}

#[test]
fn each_algorithm_herald_names_crosses_either_way_and_no_other_does() {
    let named = [
        (
            Algorithm::HmacSha256,
            lunarlight_crypto::Algorithm::HmacSha256,
        ),
        (Algorithm::Ed25519, lunarlight_crypto::Algorithm::Ed25519),
        (
            Algorithm::RsaSha256,
            lunarlight_crypto::Algorithm::RsaPkcs1Sha256,
        ),
    ];
    for (heralds, lunarlights) in named {
        assert_eq!(algorithm_to_lunarlight(heralds), lunarlights);
        assert_eq!(algorithm_to_herald(lunarlights), Ok(heralds));
    }
    let others = lunarlight_crypto::Algorithm::ALL
        .into_iter()
        .filter(|algorithm| named.iter().all(|(_, known)| known != algorithm));
    assert_eq!(others.clone().count(), 15);
    for other in others {
        assert_eq!(
            algorithm_to_herald(other),
            Err(Unbridged::Algorithm),
            "{other}"
        );
    }
}

#[test]
fn a_sealing_crosses_either_way_whole() {
    let heralds = Sealing {
        purpose: "token",
        bound: b"record",
    };
    let lunarlights = lunarlight_crypto::Sealing::new("token", b"record");
    assert_eq!(sealing_to_lunarlight(heralds), lunarlights);
    assert_eq!(sealing_to_herald(lunarlights), Ok(heralds));
    assert_eq!(
        sealing_to_herald(lunarlights.with_cipher(lunarlight_crypto::Cipher::ChaCha20Poly1305)),
        Err(Unbridged::Cipher)
    );
}

#[test]
fn each_refusal_reads_as_a_sentence() {
    let said = [
        (
            Unbridged::Bytes,
            "a value is bytes, which herald binds and reads none of",
        ),
        (
            Unbridged::Algorithm,
            "herald neither signs nor checks under the algorithm",
        ),
        (Unbridged::Cipher, "herald seals nothing with the cipher"),
    ];
    for (refusal, sentence) in said {
        assert_eq!(refusal.to_string(), sentence);
    }
}
