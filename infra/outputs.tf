output "dynamodb_table_name" {
  value = aws_dynamodb_table.main.name
}

output "dynamodb_table_arn" {
  value = aws_dynamodb_table.main.arn
}

output "uploads_bucket_name" {
  value = aws_s3_bucket.uploads.bucket
}

output "lambda_function_name" {
  value = aws_lambda_function.api.function_name
}

output "cloudfront_domain" {
  value = var.cloudfront_enabled ? aws_cloudfront_distribution.api[0].domain_name : ""
}

output "api_base_url" {
  value = var.cloudfront_enabled ? "https://${aws_cloudfront_distribution.api[0].domain_name}" : trimsuffix(aws_lambda_function_url.api.function_url, "/")
}

output "ssm_bootstrap_admin_password_param" {
  value = aws_ssm_parameter.bootstrap_admin_password.name
}
