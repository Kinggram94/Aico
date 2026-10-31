use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::local_workflows::LocalWorkflow;
use crate::models::{Attachment, WorkflowRunInput, WorkflowRunMedia};
use crate::remote::{manager, HttpError};
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteMediaTarget {
    node_id: String,
    input_name: String,
    title: String,
    kind: String,
    label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteResolution {
    multiple: u32,
    current_width: Option<u32>,
    current_height: Option<u32>,
    current_ratio: Option<String>,
    current_megapixels: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteWorkflowView {
    filename: String,
    name: String,
    folder: String,
    kind: String,
    models: Vec<String>,
    prompt_mode: String,
    has_negative: bool,
    requires_media: bool,
    media_targets: Vec<RemoteMediaTarget>,
    supports_resolution: bool,
    resolution: Option<RemoteResolution>,
    outputs: Vec<String>,
    runnable: bool,
    run_note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRunRequest {
    #[serde(default)]
    pub conversation_id: Option<String>,
    pub filename: String,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub negative_prompt: Option<String>,
    #[serde(default)]
    pub aspect_ratio: Option<String>,
    #[serde(default)]
    pub megapixels: Option<f64>,
    #[serde(default)]
    pub attachment_ids: Vec<String>,
    #[serde(default)]
    pub media: Vec<WorkflowRunMedia>,
}

fn validate_run_request(request: &RemoteRunRequest) -> Result<(), String> {
    if request.filename.trim().is_empty() {
        return Err("请选择工作流".into());
    }
    if request.conversation_id.as_deref().unwrap_or("").trim().is_empty()
        && !request.attachment_ids.is_empty()
    {
        return Err("附件必须归属于会话".into());
    }
    if request.megapixels.is_some_and(|value| !value.is_finite() || value <= 0.0) {
        return Err("分辨率参数无效".into());
    }
    for media in &request.media {
        if media.attachment_id.is_some() == media.asset_id.is_some() {
            return Err("每个素材需要且只能提供一个 attachmentId 或 assetId".into());
        }
    }
    Ok(())
}

fn workflow_view(workflow: &LocalWorkflow) -> RemoteWorkflowView {
    let prompt_mode = match workflow.primary_prompt() {
        None => "none",
        Some(target) if target.structured => "structured",
        Some(_) => "simple",
    };
    let resolution = workflow
        .resolution_targets
        .first()
        .map(|target| RemoteResolution {
            multiple: target.multiple,
            current_width: target.current_width,
            current_height: target.current_height,
            current_ratio: target.current_ratio.clone(),
            current_megapixels: target.current_megapixels,
        });
    RemoteWorkflowView {
        filename: workflow.filename.clone(),
        name: workflow.name.clone(),
        folder: workflow.folder.clone(),
        kind: workflow.kind.clone(),
        models: workflow.models.clone(),
        prompt_mode: prompt_mode.into(),
        has_negative: workflow.negative_prompt().is_some(),
        requires_media: workflow.requires_media,
        media_targets: workflow
            .media_targets
            .iter()
            .map(|target| RemoteMediaTarget {
                node_id: target.node_id.clone(),
                input_name: target.input_name.clone(),
                title: target.title.clone(),
                kind: target.kind.clone(),
                label: target.label(),
            })
            .collect(),
        supports_resolution: !workflow.resolution_targets.is_empty(),
        resolution,
        outputs: workflow.outputs.clone(),
        runnable: workflow.runnable,
        run_note: workflow
            .run_note
            .clone()
            .or_else(|| workflow.run_block_reason()),
    }
}

fn decode_component(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'%' && index + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex_value(bytes[index + 1]), hex_value(bytes[index + 2])) {
                out.push(high * 16 + low);
                index += 3;
                continue;
            }
        }
        out.push(if byte == b'+' { b' ' } else { byte });
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn is_supported_image(bytes: &[u8]) -> bool {
    matches!(
        image::guess_format(bytes),
        Ok(image::ImageFormat::Png
            | image::ImageFormat::Jpeg
            | image::ImageFormat::WebP
            | image::ImageFormat::Gif
            | image::ImageFormat::Bmp)
    )
}

pub fn save_upload(
    app: &AppState,
    conversation_id: &str,
    content_type: &str,
    filename: &str,
    bytes: &[u8],
) -> Result<Attachment, HttpError> {
    if !content_type.to_ascii_lowercase().starts_with("image/") {
        return Err((400, "只支持图片素材".into()));
    }
    if !is_supported_image(bytes) {
        return Err((400, "只支持图片素材".into()));
    }
    app.inner
        .db
        .get_conversation(conversation_id)
        .map_err(|_| (404, "会话不存在".into()))?;
    let decoded = decode_component(filename);
    let name = decoded
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("upload")
        .trim();
    let name = if name.is_empty() { "upload" } else { name };
    let attachment = app
        .inner
        .attachments
        .save_bytes(name, bytes)
        .map_err(|error| (400, error.to_string()))?;
    app.inner
        .db
        .insert_attachment(Some(conversation_id), None, &attachment)
        .map_err(|error| (500, error.to_string()))?;
    Ok(attachment)
}

pub fn workflows_json(app: &AppState) -> Value {
    let settings = app.inner.settings.public();
    let status = app.inner.comfy.status();
    let workflows = crate::local_workflows::scan(&settings.comfyui.portable_path);
    json!({
        "comfy": { "state": status.state, "detail": status.detail },
        "workflows": workflows.iter().map(workflow_view).collect::<Vec<_>>()
    })
}

pub fn start_remote_workflow(
    app: &AppState,
    request: RemoteRunRequest,
) -> Result<(String, String), HttpError> {
    validate_run_request(&request).map_err(|message| (400, message))?;
    let conversation_id = match request
        .conversation_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(id) => id.to_string(),
        None => app
            .inner
            .db
            .create_conversation(Default::default())
            .map_err(|error| (500, error.to_string()))?
            .id,
    };
    let input = WorkflowRunInput {
        conversation_id: conversation_id.clone(),
        filename: request.filename.trim().to_string(),
        prompt: request.prompt,
        negative_prompt: request.negative_prompt,
        media: request.media,
        attachment_ids: request.attachment_ids,
        aspect_ratio: request.aspect_ratio,
        megapixels: request.megapixels,
        retry: false,
        source: None,
        save_to_assets: None,
        seed: None,
        steps: None,
        cfg: None,
        batch: None,
    };
    let start = crate::commands::workflows::start_workflow_input(app.clone(), input, |run_id| {
        let run_id = run_id.to_string();
        std::sync::Arc::new(move |event| {
            manager().push_event(&run_id, &event);
            true
        })
    })
    .map_err(|error| (500, error.to_string()))?;
    Ok((start.run_id, start.conversation_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_workflows::{MediaTarget, PromptTarget, ResolutionTarget};

    fn sample_workflow(structured: bool) -> LocalWorkflow {
        LocalWorkflow {
            filename: "图像编辑/a.json".into(),
            name: "A".into(),
            folder: "图像编辑".into(),
            kind: "image".into(),
            models: vec!["m.safetensors".into()],
            prompt_targets: vec![PromptTarget {
                node_id: "6".into(),
                class_type: "CLIPTextEncode".into(),
                input_name: "text".into(),
                title: "正向".into(),
                role: "positive".into(),
                primary: true,
                confident: true,
                structured,
                current: String::new(),
            }],
            media_inputs: vec!["image".into()],
            media_targets: vec![MediaTarget {
                node_id: "3".into(),
                class_type: "LoadImage".into(),
                input_name: "image".into(),
                title: "参考图".into(),
                kind: "image".into(),
                current: String::new(),
            }],
            resolution_targets: vec![ResolutionTarget {
                node_id: "5".into(),
                class_type: "EmptyLatentImage".into(),
                title: "尺寸".into(),
                kind: "latent".into(),
                multiple: 64,
                current_width: Some(1024),
                current_height: Some(1024),
                current_ratio: Some("1:1".into()),
                current_megapixels: Some(1.0),
            }],
            sampler_targets: Vec::new(),
            batch_targets: Vec::new(),
            node_classes: vec!["CLIPTextEncode".into()],
            outputs: vec!["image".into()],
            requires_media: true,
            runnable: true,
            run_note: None,
        }
    }

    #[test]
    fn maps_simple_prompt_media_and_resolution() {
        let mut workflow = sample_workflow(false);
        workflow.prompt_targets.push(PromptTarget {
            node_id: "7".into(),
            class_type: "CLIPTextEncode".into(),
            input_name: "text".into(),
            title: "负向".into(),
            role: "negative".into(),
            primary: false,
            confident: true,
            structured: false,
            current: String::new(),
        });
        let view = workflow_view(&workflow);
        assert_eq!(view.prompt_mode, "simple");
        assert!(view.has_negative);
        assert_eq!(view.media_targets[0].node_id, "3");
        assert_eq!(view.media_targets[0].label, "参考图 #3");
        assert!(view.supports_resolution);
        assert_eq!(view.resolution.as_ref().unwrap().multiple, 64);
        assert_eq!(view.run_note, None);
    }

    #[test]
    fn marks_structured_and_missing_prompt_modes() {
        let structured = workflow_view(&sample_workflow(true));
        assert_eq!(structured.prompt_mode, "structured");

        let mut no_prompt = sample_workflow(false);
        no_prompt.prompt_targets.clear();
        assert_eq!(workflow_view(&no_prompt).prompt_mode, "none");
    }

    #[test]
    fn falls_back_to_block_reason_when_not_runnable() {
        let mut workflow = sample_workflow(false);
        workflow.runnable = false;
        workflow.outputs.clear();
        let view = workflow_view(&workflow);
        assert_eq!(view.run_note.as_deref(), Some("未识别到图片或视频输出节点"));
    }

    #[test]
    fn rejects_attachments_without_conversation() {
        let request = RemoteRunRequest {
            conversation_id: None,
            filename: "a.json".into(),
            prompt: String::new(),
            negative_prompt: None,
            aspect_ratio: None,
            megapixels: None,
            attachment_ids: vec!["att-1".into()],
            media: Vec::new(),
        };
        assert!(validate_run_request(&request).is_err());
    }

    #[test]
    fn rejects_media_without_source() {
        let request = RemoteRunRequest {
            conversation_id: Some("c1".into()),
            filename: "a.json".into(),
            prompt: String::new(),
            negative_prompt: None,
            aspect_ratio: None,
            megapixels: None,
            attachment_ids: Vec::new(),
            media: vec![crate::models::WorkflowRunMedia {
                attachment_id: None,
                asset_id: None,
                slot: Some("3".into()),
            }],
        };
        assert!(validate_run_request(&request).is_err());
    }

    #[test]
    fn decodes_percent_encoded_filename() {
        assert_eq!(decode_component("my%20image.png"), "my image.png");
        assert_eq!(decode_component("plain.png"), "plain.png");
        assert_eq!(decode_component("a%3Db.png"), "a=b.png");
    }

    #[test]
    fn accepts_only_supported_image_magic() {
        const PNG_SIGNATURE: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        assert!(is_supported_image(PNG_SIGNATURE));
        assert!(!is_supported_image(b"plain UTF-8 text, not an image"));
        assert!(!is_supported_image(&[]));
    }

    #[test]
    fn accepts_text_run_without_conversation() {
        let request = RemoteRunRequest {
            conversation_id: None,
            filename: "a.json".into(),
            prompt: "hi".into(),
            negative_prompt: None,
            aspect_ratio: Some("1:1".into()),
            megapixels: Some(1.0),
            attachment_ids: Vec::new(),
            media: Vec::new(),
        };
        assert!(validate_run_request(&request).is_ok());
    }
}
