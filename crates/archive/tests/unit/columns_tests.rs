// -------------------------------------------------------------------------------------------------
//  SPDX-License-Identifier: Apache-2.0
//  Copyright 2026 Bijective Labs
//  https://bijectivelabs.dev
//
//  Licensed under the Apache License, Version 2.0 (the "License");
//  you may not use this file except in compliance with the License.
//  You may obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0
//
//  Unless required by applicable law or agreed to in writing, software
//  distributed under the License is distributed on an "AS IS" BASIS,
//  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//  See the License for the specific language governing permissions and
//  limitations under the License.
// -------------------------------------------------------------------------------------------------

use crate::columns::{Column, expand, ints, opt_i64, optional, required, rows_in, texts};

#[test]
fn optional_encodes_some_and_none() {
    let (values, defs) = optional(vec![Some(1), None, Some(3)].into_iter());
    assert_eq!(values, vec![1, 3]);
    assert_eq!(defs, vec![1, 0, 1]);
}

#[test]
fn optional_with_all_some_has_all_ones() {
    let (values, defs) = optional(vec![Some(1), Some(2)].into_iter());
    assert_eq!(values, vec![1, 2]);
    assert_eq!(defs, vec![1, 1]);
}

#[test]
fn optional_with_all_none_has_all_zeros() {
    let (values, defs) = optional(vec![None::<i64>, None].into_iter());
    assert_eq!(values, Vec::<i64>::new());
    assert_eq!(defs, vec![0, 0]);
}

#[test]
fn expand_without_defs_returns_all_some() {
    let values = vec![10, 20, 30];
    let out = expand(&values, None, 3).unwrap();
    assert_eq!(out, vec![Some(10), Some(20), Some(30)]);
}

#[test]
fn expand_without_defs_mismatched_length_fails() {
    let values = vec![10, 20];
    let err = expand(&values, None, 3).unwrap_err();
    assert!(err.contains("2 values for 3 rows"));
}

#[test]
fn expand_with_defs_reconstructs_optionals() {
    let values = vec![10, 30];
    let defs = vec![1, 0, 1];
    let out = expand(&values, Some(&defs), 3).unwrap();
    assert_eq!(out, vec![Some(10), None, Some(30)]);
}

#[test]
fn expand_with_defs_mismatched_length_fails() {
    let values = vec![10];
    let defs = vec![1, 0, 1];
    let err = expand(&values, Some(&defs), 3).unwrap_err();
    assert!(err.contains("values and levels disagree"));
}

#[test]
fn expand_with_extra_values_fails() {
    let values = vec![10, 20, 30];
    let defs = vec![1, 0];
    let err = expand(&values, Some(&defs), 2).unwrap_err();
    assert!(err.contains("values and levels disagree"));
}

#[test]
fn ints_from_i64_column() {
    let col = Column::I64 { values: vec![1, 2, 3], defs: None };
    let out = ints(&col, 3, "test").unwrap();
    assert_eq!(out, vec![Some(1), Some(2), Some(3)]);
}

#[test]
fn ints_from_i32_column() {
    let col = Column::I32 { values: vec![1, 2, 3], defs: None };
    let out = ints(&col, 3, "test").unwrap();
    assert_eq!(out, vec![Some(1), Some(2), Some(3)]);
}

#[test]
fn ints_from_i64_with_defs() {
    let col = Column::I64 { values: vec![10, 30], defs: Some(vec![1, 0, 1]) };
    let out = ints(&col, 3, "test").unwrap();
    assert_eq!(out, vec![Some(10), None, Some(30)]);
}

#[test]
fn ints_from_text_column_fails() {
    let col = Column::Text { values: vec!["a".into()], defs: None };
    let err = ints(&col, 1, "test").unwrap_err();
    assert!(err.contains("test is text, not an integer"));
}

#[test]
fn texts_from_text_column() {
    let col = Column::Text { values: vec!["a".into(), "b".into()], defs: None };
    let out = texts(&col, 2, "test").unwrap();
    assert_eq!(out, vec![Some("a".to_string()), Some("b".to_string())]);
}

#[test]
fn texts_from_text_with_defs() {
    let col = Column::Text { values: vec!["x".into(), "y".into()], defs: Some(vec![1, 0, 1]) };
    let out = texts(&col, 3, "test").unwrap();
    assert_eq!(out, vec![Some("x".to_string()), None, Some("y".to_string())]);
}

#[test]
fn texts_from_i64_column_fails() {
    let col = Column::I64 { values: vec![1], defs: None };
    let err = texts(&col, 1, "test").unwrap_err();
    assert_eq!(err, "test: not text");
}

#[test]
fn rows_in_i64_no_defs() {
    let col = Column::I64 { values: vec![1, 2, 3], defs: None };
    assert_eq!(rows_in(std::slice::from_ref(&col)), 3);
}

#[test]
fn rows_in_i64_with_defs() {
    let col = Column::I64 { values: vec![1, 2], defs: Some(vec![1, 0, 1]) };
    assert_eq!(rows_in(std::slice::from_ref(&col)), 3);
}

#[test]
fn rows_in_i32_no_defs() {
    let col = Column::I32 { values: vec![1, 2], defs: None };
    assert_eq!(rows_in(std::slice::from_ref(&col)), 2);
}

#[test]
fn rows_in_text_no_defs() {
    let col = Column::Text { values: vec!["a".into(), "b".into()], defs: None };
    assert_eq!(rows_in(std::slice::from_ref(&col)), 2);
}

#[test]
fn rows_in_empty_columns() {
    assert_eq!(rows_in(&[]), 0);
}

#[test]
fn required_returns_value_when_some() {
    assert_eq!(required(Some(42), "test").unwrap(), 42);
}

#[test]
fn required_fails_when_none() {
    let err = required(None::<i64>, "test").unwrap_err();
    assert_eq!(err, "test is absent in a required column");
}

#[test]
fn opt_i64_creates_optional_column() {
    let col = opt_i64(vec![Some(1), None, Some(3)].into_iter());
    match col {
        Column::I64 { values, defs } => {
            assert_eq!(values, vec![1, 3]);
            assert_eq!(defs, Some(vec![1, 0, 1]));
        }
        _ => panic!("expected I64"),
    }
}
