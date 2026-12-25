use crate::models::{ExportedCertificate, Question, QuestionOption};
use crate::services::{CertificateService, QuestionService};

pub struct DataService;

impl DataService {
    /// 모든 자격증과 관련 문제들을 JSON 문자열로 내보냅니다.
    pub async fn export_data() -> Result<String, String> {
        let certificates = CertificateService::get_all().await?;
        let mut export_data = Vec::new();

        for cert in certificates {
            let questions = QuestionService::get_by_certificate(&cert.id).await?;
            export_data.push(ExportedCertificate {
                certificate: cert,
                questions,
            });
        }

        serde_json::to_string_pretty(&export_data).map_err(|e| e.to_string())
    }

    /// JSON 파일로부터 데이터를 가져와 DB에 저장하며, 진행률을 콜백으로 보고합니다.
    /// 모든 문제와 보기에는 새 UUID가 발급되며, 태그/북마크 정보도 함께 복원됩니다.
    pub async fn import_data_with_progress<F>(
        json_str: &str,
        on_progress: F,
    ) -> Result<String, String>
    where
        F: Fn(usize, usize),
    {
        if json_str.trim().is_empty() {
            return Err("가져올 파일이 비어 있습니다.".to_string());
        }

        let imported_data: Vec<ExportedCertificate> = serde_json::from_str(json_str)
            .map_err(|e| format!("JSON 형식이 올바르지 않습니다: {}", e))?;

        let total_questions: usize = imported_data
            .iter()
            .filter(|c| !c.certificate.name.trim().is_empty())
            .map(|c| c.questions.len())
            .sum();

        let mut processed = 0usize;
        let mut created_certs = 0usize;
        let mut created_questions = 0usize;
        let mut failed_questions = 0usize;
        let mut first_error: Option<String> = None;

        on_progress(0, total_questions);

        for exported_cert in imported_data {
            if exported_cert.certificate.name.trim().is_empty() {
                continue;
            }

            let new_cert = CertificateService::create(
                exported_cert.certificate.name,
                exported_cert.certificate.description,
            )
            .await?;
            created_certs += 1;

            for var in exported_cert.questions {
                let mut question = Question::new(new_cert.id.clone(), var.content);
                question.explanation = var.explanation;
                question.is_bookmarked = var.is_bookmarked;
                question.tags = var.tags;
                question.options = var
                    .options
                    .into_iter()
                    .enumerate()
                    .map(|(idx, opt)| {
                        let mut new_opt = QuestionOption::new(opt.content, opt.is_correct);
                        new_opt.explanation = opt.explanation;
                        new_opt.display_order = idx as i32;
                        new_opt
                    })
                    .collect();

                match QuestionService::create(question).await {
                    Ok(_) => created_questions += 1,
                    Err(e) => {
                        failed_questions += 1;
                        if first_error.is_none() {
                            first_error = Some(e);
                        }
                    }
                }
                processed += 1;
                on_progress(processed, total_questions);
            }
        }

        if failed_questions > 0 {
            Err(format!(
                "부분 완료: 자격증 {}개, 문제 {}개 생성 / {}개 실패 ({})",
                created_certs,
                created_questions,
                failed_questions,
                first_error.unwrap_or_default()
            ))
        } else {
            Ok(format!(
                "가져오기 완료! {}개의 자격증과 {}개의 문제가 생성되었습니다.",
                created_certs, created_questions
            ))
        }
    }
}
