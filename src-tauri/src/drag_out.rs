//! 向外拖拽文件：原生 OLE `DoDragDrop`
//!
//! 复刻 crabnebula 的 `drag` crate 思路，但只保留最小闭环：
//! 1. `ILCreateFromPathW` 把路径转成 PIDL；
//! 2. `SHCreateShellItemArrayFromIDLists` 组装成 Shell 数组；
//! 3. `BindToHandler(BHID_DataObject)` 直接借用 Shell 的 `IDataObject`——
//!    它自带 `CF_HDROP`、`Shell IDList`、`FileDescriptor` 等全部剪贴板格式，
//!    资源管理器 / 微信 / QQ / 邮件客户端都能接，比手写 IDataObject 稳；
//! 4. 自己实现一个最小的 `IDropSource` 处理 ESC 取消与左键释放；
//! 5. `DoDragDrop` 阻塞直到落点确定。
//!
//! 注意：必须在已 `OleInitialize` 的 UI 线程上调用，`DoDragDrop` 内部自带
//! 消息泵，阻塞主线程是拖拽的常态而非故障。

use std::path::PathBuf;

use windows::core::{implement, Error, HRESULT, HSTRING, PCWSTR, Result};
use windows::Win32::Foundation::{
    BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, E_INVALIDARG, S_OK,
};
use windows::Win32::System::Com::{CoTaskMemFree, IDataObject};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, OleInitialize, DROPEFFECT, DROPEFFECT_COPY,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    ILCreateFromPathW, IShellItemArray, SHCreateShellItemArrayFromIDLists, BHID_DataObject,
};

/// 拖拽源：ESC 取消，左键松开即投放，其余情况继续拖
#[implement(IDropSource)]
struct FileDropSource;

#[allow(non_snake_case)]
impl IDropSource_Impl for FileDropSource {
    fn QueryContinueDrag(&self, fescapepressed: BOOL, grfkeystate: MODIFIERKEYS_FLAGS) -> HRESULT {
        if fescapepressed.as_bool() {
            DRAGDROP_S_CANCEL
        } else if (grfkeystate & MK_LBUTTON) == MODIFIERKEYS_FLAGS(0) {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// 借用 Shell 的数据对象；拿不到时返回错误，前端据此提示
fn shell_data_object(paths: &[PathBuf]) -> Result<IDataObject> {
    unsafe {
        let mut pids: Vec<*const ITEMIDLIST> = Vec::with_capacity(paths.len());
        for path in paths {
            let wide: Vec<u16> = {
                use std::os::windows::ffi::OsStrExt;
                path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
            };
            let pid = ILCreateFromPathW(PCWSTR::from_raw(wide.as_ptr()));
            if pid.is_null() {
                for done in &pids {
                    CoTaskMemFree(Some(*done as *const core::ffi::c_void));
                }
                return Err(Error::new(
                    E_INVALIDARG,
                    HSTRING::from(format!("无效路径：{}", path.display())),
                ));
            }
            pids.push(pid.cast_const());
        }

        let array: Result<IShellItemArray> = SHCreateShellItemArrayFromIDLists(&pids);

        // Shell 数组会复制 PIDL，这里可以安全释放
        for pid in &pids {
            CoTaskMemFree(Some(*pid as *const core::ffi::c_void));
        }

        let array = array?;
        array.BindToHandler(None, &BHID_DataObject)
    }
}

fn init_ole() {
    unsafe {
        // 已经初始化过（RPC_E_CHANGED_MODE 等）也视为可用
        let _ = OleInitialize(Some(std::ptr::null_mut()));
    }
}

/// 启动一次拖拽，阻塞到用户松手或按 ESC。
/// 返回 `true` 表示文件已被目标接收。
pub fn start_file_drag(paths: Vec<PathBuf>) -> Result<bool> {
    init_ole();
    let data_object = shell_data_object(&paths)?;
    let drop_source: IDropSource = FileDropSource.into();

    unsafe {
        let mut effect = DROPEFFECT::default();
        let _ = DoDragDrop(
            &data_object,
            &drop_source,
            DROPEFFECT_COPY,
            &mut effect,
        );
        Ok(effect.contains(DROPEFFECT_COPY))
    }
}
