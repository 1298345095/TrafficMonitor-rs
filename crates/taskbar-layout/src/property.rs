//! Diagnostics property ownership and reversible local-value changes.
use crate::bindings::{
    BaseValueSourceLocal, IVisualTreeService3, IXamlDiagnostics, PropertyChainSource,
    PropertyChainValue, SourceInfo,
};
use std::{mem::ManuallyDrop, ptr};
use windows::Foundation::IPropertyValue;
use windows::Win32::{
    Foundation::{E_FAIL, E_INVALIDARG},
    System::Com::CoTaskMemFree,
};
use windows_core::{BSTR, IInspectable, Interface};
use windows_result::Result;

const VALUE_READ_ONLY: i64 = 2;
const VALUE_BINDING: i64 = 16;

#[derive(Clone, Copy)]
pub(crate) enum Change {
    MaxWidth,
    LeftMargin,
    RightMargin,
}

#[derive(Clone, Debug, serde::Serialize)]
pub(crate) struct Property {
    pub index: u32,
    pub name: String,
    pub kind: String,
    pub value: String,
    pub local: bool,
    pub metadata: i64,
}

pub(crate) fn parse_margin(value: &str) -> Option<[f64; 4]> {
    let mut values = value.split(',');
    let mut sides = [0.0; 4];
    for side in &mut sides {
        *side = values.next()?.parse::<f64>().ok()?;
        if !side.is_finite() {
            return None;
        }
    }
    values.next().is_none().then_some(sides)
}

#[derive(Default)]
struct Chain {
    source_count: u32,
    sources: *mut PropertyChainSource,
    value_count: u32,
    values: *mut PropertyChainValue,
}

unsafe fn free_source(source: &mut SourceInfo) {
    // SAFETY: the SDK transfers each of these BSTR allocations to its caller.
    unsafe {
        ManuallyDrop::drop(&mut source.FileName);
        ManuallyDrop::drop(&mut source.Hash);
    }
}

impl Drop for Chain {
    fn drop(&mut self) {
        // SAFETY: successful SDK output is an owned CoTaskMem array with individually owned BSTRs.
        unsafe {
            if !self.sources.is_null() {
                for index in 0..self.source_count as usize {
                    let mut source = ptr::read(self.sources.add(index));
                    ManuallyDrop::drop(&mut source.TargetType);
                    ManuallyDrop::drop(&mut source.Name);
                    free_source(&mut source.SrcInfo);
                }
                CoTaskMemFree(Some(self.sources.cast()));
            }
            if !self.values.is_null() {
                for index in 0..self.value_count as usize {
                    let mut value = ptr::read(self.values.add(index));
                    ManuallyDrop::drop(&mut value.Type);
                    ManuallyDrop::drop(&mut value.DeclaringType);
                    ManuallyDrop::drop(&mut value.ValueType);
                    ManuallyDrop::drop(&mut value.ItemType);
                    ManuallyDrop::drop(&mut value.Value);
                    ManuallyDrop::drop(&mut value.PropertyName);
                }
                CoTaskMemFree(Some(self.values.cast()));
            }
        }
    }
}

pub(crate) fn get(service: &IVisualTreeService3, element: u64, name: &str) -> Result<Property> {
    list(service, element)?
        .into_iter()
        .find(|property| property.name == name)
        .ok_or_else(|| E_INVALIDARG.into())
}

pub(crate) fn number(service: &IVisualTreeService3, element: u64, name: &str) -> Result<f64> {
    let property = get(service, element, name)?;
    let diagnostics: IXamlDiagnostics = service.cast()?;
    let mut handle = 0;
    // SAFETY: this mailbox owns the XAML thread; retain and read the exact boxed double.
    unsafe {
        service
            .GetProperty(element, property.index, &raw mut handle)
            .ok()?;
        diagnostics
            .GetIInspectableFromHandle(handle)?
            .cast::<IPropertyValue>()?
            .GetDouble()
    }
}

pub(crate) fn list(service: &IVisualTreeService3, element: u64) -> Result<Vec<Property>> {
    let mut chain = Chain::default();
    // SAFETY: called on the element's UI thread; the guard owns any returned SDK allocations.
    unsafe {
        service
            .GetPropertyValuesChain(
                element,
                &raw mut chain.source_count,
                &raw mut chain.sources,
                &raw mut chain.value_count,
                &raw mut chain.values,
            )
            .ok()?;
    }
    if chain.values.is_null() || chain.sources.is_null() {
        return Err(E_FAIL.into());
    }
    // SAFETY: array counts and pointers were supplied together by a successful SDK call.
    let values = unsafe { std::slice::from_raw_parts(chain.values, chain.value_count as usize) };
    let mut result = Vec::new();
    for value in values.iter().filter(|value| !value.Overridden.as_bool()) {
        if value.PropertyChainIndex >= chain.source_count {
            return Err(E_FAIL.into());
        }
        // SAFETY: the index is checked against the SDK source-array length.
        let source = unsafe { &*chain.sources.add(value.PropertyChainIndex as usize) };
        result.push(Property {
            index: value.Index,
            name: value.PropertyName.display().to_string(),
            kind: value.Type.display().to_string(),
            value: value.Value.display().to_string(),
            local: source.Source == BaseValueSourceLocal,
            metadata: value.MetadataBits,
        });
    }
    Ok(result)
}

pub(crate) struct Lease {
    pub element: u64,
    pub original: Property,
    original_value: Option<IInspectable>,
    value: u64,
    applied: bool,
    written: Option<Value>,
}

#[derive(PartialEq)]
enum Value {
    Double(f64),
    Thickness(String),
}

impl Lease {
    pub fn prepare(
        service: &IVisualTreeService3,
        element: u64,
        width: f64,
        change: Change,
    ) -> Result<Self> {
        if !width.is_finite() || width < 0.0 {
            return Err(E_INVALIDARG.into());
        }
        let margin = !matches!(change, Change::MaxWidth);
        let original = get(service, element, if margin { "Margin" } else { "MaxWidth" })?;
        if original.metadata & (VALUE_READ_ONLY | VALUE_BINDING) != 0 {
            return Err(E_INVALIDARG.into());
        }
        let diagnostics: IXamlDiagnostics = service.cast()?;
        let original_value = if original.local {
            let mut handle = 0;
            // SAFETY: retain the actual boxed local value on its owning UI thread. A diagnostics
            // property handle alone may retire when SetProperty replaces that property's value.
            unsafe {
                service
                    .GetProperty(element, original.index, &raw mut handle)
                    .ok()?;
                Some(diagnostics.GetIInspectableFromHandle(handle)?)
            }
        } else {
            None
        };
        let requested = if margin {
            let sides = parse_margin(&original.value).ok_or(E_INVALIDARG)?;
            format!(
                "{},{},{},{}",
                sides[0]
                    + if matches!(change, Change::LeftMargin) {
                        width
                    } else {
                        0.0
                    },
                sides[1],
                sides[2]
                    + if matches!(change, Change::RightMargin) {
                        width
                    } else {
                        0.0
                    },
                sides[3]
            )
        } else {
            width.to_string()
        };
        // SAFETY: metadata supplies the exact value type; only Double or Thickness is created.
        let value =
            unsafe { service.CreateInstance(&BSTR::from(&original.kind), &BSTR::from(requested))? };
        Ok(Self {
            element,
            original,
            original_value,
            value,
            applied: false,
            written: None,
        })
    }

    fn current_value(&self, service: &IVisualTreeService3) -> Result<Value> {
        if self.original.name == "Margin" {
            return Ok(Value::Thickness(
                get(service, self.element, "Margin")?.value,
            ));
        }
        let diagnostics: IXamlDiagnostics = service.cast()?;
        let mut current_handle = 0;
        // SAFETY: diagnostics' display string rounds doubles, so compare the actual boxed value.
        unsafe {
            service
                .GetProperty(self.element, self.original.index, &raw mut current_handle)
                .ok()?;
            diagnostics
                .GetIInspectableFromHandle(current_handle)?
                .cast::<IPropertyValue>()?
                .GetDouble()
                .map(Value::Double)
        }
    }

    pub fn apply(&mut self, service: &IVisualTreeService3) -> Result<()> {
        // SAFETY: called after the UI owner retained this undo record, on the element's thread.
        unsafe {
            service
                .SetProperty(self.element, self.value, self.original.index)
                .ok()?;
        }
        self.applied = true;
        // Layout doubles can be stored internally as floats. Capture the value actually accepted
        // by XAML instead of comparing its rounded display string or the requested double.
        self.written = Some(self.current_value(service)?);
        Ok(())
    }

    pub fn restore(&self, service: &IVisualTreeService3) -> Result<()> {
        if !self.applied {
            return Ok(());
        }
        let current = get(service, self.element, &self.original.name)?;
        if !current.local || Some(self.current_value(service)?) != self.written {
            if self.written.is_none() {
                return Err(E_FAIL.into());
            }
            // Another layout owner replaced the value; leave its current property untouched.
            return Ok(());
        }
        // SAFETY: restore the saved local value or remove only this adapter's local override.
        unsafe {
            if let Some(value) = &self.original_value {
                let diagnostics: IXamlDiagnostics = service.cast()?;
                let handle = diagnostics.RegisterInstance(value)?;
                service
                    .SetProperty(self.element, handle, self.original.index)
                    .ok()
            } else {
                service
                    .ClearProperty(self.element, self.original.index)
                    .ok()
            }
        }
    }

    pub fn is_current(&self, service: &IVisualTreeService3) -> Result<bool> {
        Ok(self.applied
            && self.written.is_some()
            && get(service, self.element, &self.original.name)?.local
            && Some(self.current_value(service)?) == self.written)
    }
}
