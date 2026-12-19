use std::fs::File;
use std::io;

#[derive(Debug)]
pub struct CurrentUserSecurity {
    #[cfg(windows)]
    acl: [u32; 64],
}

#[cfg(windows)]
mod native {
    use super::CurrentUserSecurity;
    use super::File;
    use super::io;
    use core::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::ERROR_INVALID_PARAMETER;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Foundation::WAIT_OBJECT_0;
    use windows::Win32::Security::ACL;
    use windows::Win32::Security::ACL_REVISION;
    use windows::Win32::Security::AddAccessAllowedAce;
    use windows::Win32::Security::Authorization::SE_FILE_OBJECT;
    use windows::Win32::Security::Authorization::SetSecurityInfo;
    use windows::Win32::Security::DACL_SECURITY_INFORMATION;
    use windows::Win32::Security::GetTokenInformation;
    use windows::Win32::Security::InitializeAcl;
    use windows::Win32::Security::InitializeSecurityDescriptor;
    use windows::Win32::Security::PROTECTED_DACL_SECURITY_INFORMATION;
    use windows::Win32::Security::PSECURITY_DESCRIPTOR;
    use windows::Win32::Security::SE_DACL_PROTECTED;
    use windows::Win32::Security::SECURITY_ATTRIBUTES;
    use windows::Win32::Security::SECURITY_DESCRIPTOR;
    use windows::Win32::Security::SetSecurityDescriptorControl;
    use windows::Win32::Security::SetSecurityDescriptorDacl;
    use windows::Win32::Security::TOKEN_QUERY;
    use windows::Win32::Security::TOKEN_USER;
    use windows::Win32::Security::TokenUser;
    use windows::Win32::Storage::FileSystem::FILE_ALL_ACCESS;
    use windows::Win32::System::Threading::GetCurrentProcess;
    use windows::Win32::System::Threading::OpenProcess;
    use windows::Win32::System::Threading::OpenProcessToken;
    use windows::Win32::System::Threading::PROCESS_SYNCHRONIZE;
    use windows::Win32::System::Threading::WaitForSingleObject;
    use windows::core::Owned;

    impl CurrentUserSecurity {
        pub(crate) fn new() -> io::Result<Self> {
            // SAFETY: GetCurrentProcess returns a borrowed pseudo-handle.
            let process = unsafe { GetCurrentProcess() };
            let mut raw = HANDLE::default();
            // SAFETY: process is current and raw is writable.
            unsafe { OpenProcessToken(process, TOKEN_QUERY, &raw mut raw) }?;
            // SAFETY: successful OpenProcessToken transfers one owned token handle.
            let token: Owned<HANDLE> = unsafe { Owned::new(raw) };
            // TOKEN_USER followed by a SID of at most 68 bytes, pointer-aligned.
            let mut user = [0usize; 32];
            let mut returned = 0;
            let user_len = u32::try_from(size_of_val(&user)).map_err(io::Error::other)?;
            // SAFETY: user_len covers exactly the writable aligned user buffer.
            unsafe {
                GetTokenInformation(
                    *token,
                    TokenUser,
                    Some(user.as_mut_ptr().cast()),
                    user_len,
                    &raw mut returned,
                )
            }?;
            // SAFETY: the successful TokenUser query initialized this header and its inline SID.
            let sid = unsafe { (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid };
            let mut acl = [0u32; 64];
            let ptr = acl.as_mut_ptr().cast::<ACL>();
            let acl_len = u32::try_from(size_of_val(&acl)).map_err(io::Error::other)?;
            // SAFETY: acl is DWORD aligned and holds acl_len writable bytes.
            unsafe { InitializeAcl(ptr, acl_len, ACL_REVISION) }?;
            // SAFETY: the ACL is initialized and the user buffer remains live until the SID is copied.
            unsafe { AddAccessAllowedAce(ptr, ACL_REVISION, FILE_ALL_ACCESS.0, sid) }?;
            Ok(Self { acl })
        }

        pub(crate) fn protect_file(file: &File) -> io::Result<()> {
            let security = Self::new()?;
            let handle = HANDLE(file.as_raw_handle());
            // SAFETY: the file and initialized ACL remain alive throughout SetSecurityInfo.
            unsafe {
                SetSecurityInfo(
                    handle,
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                    None,
                    None,
                    Some(security.acl.as_ptr().cast()),
                    None,
                )
            }
            .ok()?;
            Ok(())
        }

        pub(crate) fn with_pipe_security_attributes<T>(
            &self,
            f: impl FnOnce(*mut c_void) -> io::Result<T>,
        ) -> io::Result<T> {
            let mut descriptor = SECURITY_DESCRIPTOR::default();
            let sd = PSECURITY_DESCRIPTOR((&raw mut descriptor).cast());
            // SAFETY: sd points to writable absolute descriptor storage, revision 1.
            unsafe { InitializeSecurityDescriptor(sd, 1) }?;
            let acl_ptr = self.acl.as_ptr().cast::<ACL>();
            // SAFETY: acl_ptr points to an initialized immutable ACL that outlives this call.
            unsafe { SetSecurityDescriptorDacl(sd, true, Some(acl_ptr), false) }?;
            // SAFETY: sd is initialized and the mask only protects DACL inheritance.
            unsafe { SetSecurityDescriptorControl(sd, SE_DACL_PROTECTED, SE_DACL_PROTECTED) }?;
            let mut attributes = SECURITY_ATTRIBUTES {
                nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>())
                    .map_err(io::Error::other)?,
                lpSecurityDescriptor: (&raw mut descriptor).cast(),
                bInheritHandle: false.into(),
            };
            f((&raw mut attributes).cast())
        }

        pub(crate) fn is_pid_dead(pid: u32) -> bool {
            // SAFETY: request synchronization rights only, with no handle inheritance.
            let raw = match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
                Ok(raw) => raw,
                Err(err) => return err.code() == ERROR_INVALID_PARAMETER.to_hresult(),
            };
            // SAFETY: successful OpenProcess transferred this unique kernel handle.
            let handle: Owned<HANDLE> = unsafe { Owned::new(raw) };
            // SAFETY: the process handle remains live during the nonblocking wait.
            unsafe { WaitForSingleObject(*handle, 0) == WAIT_OBJECT_0 }
        }
    }
}

#[cfg(unix)]
impl CurrentUserSecurity {
    pub(crate) fn protect_file(file: &File) -> io::Result<()> {
        use std::fs::Permissions;
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(Permissions::from_mode(0o600))
    }

    pub(crate) fn is_pid_dead(_pid: u32) -> bool {
        false
    }
}
