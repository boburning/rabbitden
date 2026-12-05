use rabbitden_core::{
    AndroidNesCheck, AndroidPspHomebrewCheck, AndroidRaHashPageImport, AndroidTreeAddress,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tauri::{
    AppHandle, Manager, Runtime,
    plugin::{Builder, PluginHandle, TauriPlugin, mobile::PluginInvokeError},
};

pub struct AndroidLibrary<R: Runtime> {
    plugin: PluginHandle<R>,
    app: AppHandle<R>,
}

impl<R: Runtime> Clone for AndroidLibrary<R> {
    fn clone(&self) -> Self {
        Self {
            plugin: self.plugin.clone(),
            app: self.app.clone(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PickRequest<'a> {
    database_path: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RegisteredFolderRequest<'a> {
    database_path: &'a str,
    root_id: &'a str,
    authority: &'a str,
    tree_document_id: &'a [u16],
    reconnect: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReadDocumentRequest<'a> {
    database_path: &'a str,
    root_id: &'a str,
    authority: &'a str,
    tree_document_id: &'a [u16],
    document_id: &'a [u16],
    #[serde(skip_serializing_if = "Option::is_none")]
    captured_at: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inventory_revision: Option<i64>,
}

impl<'a> ReadDocumentRequest<'a> {
    fn new(
        database_path: &'a str,
        root_id: &'a str,
        address: &'a AndroidTreeAddress,
        document_id: &'a [u16],
    ) -> Self {
        Self {
            database_path,
            root_id,
            authority: &address.authority,
            tree_document_id: &address.document_id,
            document_id,
            captured_at: None,
            inventory_revision: None,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NesExportRequest<'a> {
    pub database_path: &'a str,
    pub root_id: &'a str,
    pub authority: &'a str,
    pub tree_document_id: &'a [u16],
    pub document_id: &'a [u16],
    pub source_sha256: &'a str,
    pub capture_sha256: &'a str,
    pub page_game_id: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifiedPspRequest<'a> {
    pub database_path: &'a str,
    pub root_id: &'a str,
    pub authority: &'a str,
    pub tree_document_id: &'a [u16],
    pub document_id: &'a [u16],
    pub source_sha256: &'a str,
    pub inventory_revision: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedFolder {
    pub root_id: Option<String>,
}

#[derive(Deserialize)]
struct FolderAccess {
    available: bool,
}

impl<R: Runtime> AndroidLibrary<R> {
    pub async fn pick_folder(
        &self,
        database_path: &str,
    ) -> Result<PickedFolder, PluginInvokeError> {
        let webview = self
            .app
            .get_webview_window("main")
            .ok_or(PluginInvokeError::UnreachableWebview)?;
        self.plugin
            .run_mobile_plugin_with_webview_async(
                webview.as_ref(),
                "pickFolder",
                PickRequest { database_path },
            )
            .await
    }

    pub async fn check_nes(
        &self,
        database_path: &str,
        root_id: &str,
        address: &AndroidTreeAddress,
        document_id: &[u16],
    ) -> Result<AndroidNesCheck, PluginInvokeError> {
        self.read_document(
            "checkNes",
            ReadDocumentRequest::new(database_path, root_id, address, document_id),
        )
        .await
    }

    pub async fn check_psp_homebrew(
        &self,
        database_path: &str,
        root_id: &str,
        address: &AndroidTreeAddress,
        document_id: &[u16],
        revision: i64,
    ) -> Result<AndroidPspHomebrewCheck, PluginInvokeError> {
        self.read_document(
            "checkPspHomebrew",
            ReadDocumentRequest {
                inventory_revision: Some(revision),
                ..ReadDocumentRequest::new(database_path, root_id, address, document_id)
            },
        )
        .await
    }

    pub async fn scan_registered_folder(
        &self,
        database_path: &str,
        root_id: &str,
        address: &AndroidTreeAddress,
        reconnect: bool,
    ) -> Result<PickedFolder, PluginInvokeError> {
        let webview = self
            .app
            .get_webview_window("main")
            .ok_or(PluginInvokeError::UnreachableWebview)?;
        self.plugin
            .run_mobile_plugin_with_webview_async(
                webview.as_ref(),
                "scanRegisteredFolder",
                RegisteredFolderRequest {
                    database_path,
                    root_id,
                    authority: &address.authority,
                    tree_document_id: &address.document_id,
                    reconnect,
                },
            )
            .await
    }

    pub async fn import_hash_page(
        &self,
        database_path: &str,
        root_id: &str,
        address: &AndroidTreeAddress,
        document_id: &[u16],
        captured_at: &str,
    ) -> Result<AndroidRaHashPageImport, PluginInvokeError> {
        self.read_document(
            "importHashPage",
            ReadDocumentRequest {
                captured_at: Some(captured_at),
                ..ReadDocumentRequest::new(database_path, root_id, address, document_id)
            },
        )
        .await
    }

    async fn read_document<T: DeserializeOwned>(
        &self,
        command: &str,
        request: ReadDocumentRequest<'_>,
    ) -> Result<T, PluginInvokeError> {
        self.plugin.run_mobile_plugin_async(command, request).await
    }

    pub async fn folder_access(
        &self,
        address: &AndroidTreeAddress,
    ) -> Result<bool, PluginInvokeError> {
        let result: FolderAccess = self
            .plugin
            .run_mobile_plugin_async("folderAccess", address)
            .await?;
        Ok(result.available)
    }

    pub async fn export_nes<T: DeserializeOwned>(
        &self,
        request: NesExportRequest<'_>,
    ) -> Result<T, PluginInvokeError> {
        self.export_copy("exportNes", request).await
    }

    pub async fn export_psp<T: DeserializeOwned>(
        &self,
        request: VerifiedPspRequest<'_>,
    ) -> Result<T, PluginInvokeError> {
        self.export_copy("exportPsp", request).await
    }

    pub async fn open_psp_in_ppsspp<T: DeserializeOwned>(
        &self,
        request: VerifiedPspRequest<'_>,
    ) -> Result<T, PluginInvokeError> {
        self.plugin
            .run_mobile_plugin_async("openPspInPpsspp", request)
            .await
    }

    async fn export_copy<T: DeserializeOwned>(
        &self,
        command: &str,
        request: impl Serialize,
    ) -> Result<T, PluginInvokeError> {
        let webview = self
            .app
            .get_webview_window("main")
            .ok_or(PluginInvokeError::UnreachableWebview)?;
        self.plugin
            .run_mobile_plugin_with_webview_async(webview.as_ref(), command, request)
            .await
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("android-library")
        .setup(|app, api| {
            let handle = api.register_android_plugin(
                "io.github.boburning.rabbitden.androidlibrary",
                "AndroidLibraryPlugin",
            )?;
            app.manage(AndroidLibrary {
                plugin: handle,
                app: app.clone(),
            });
            Ok(())
        })
        .build()
}
