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
  value = aws_cloudfront_distribution.api.domain_name
}

output "api_base_url" {
  value = "https://${aws_cloudfront_distribution.api.domain_name}"
}

output "ssm_bootstrap_admin_password_param" {
  value = aws_ssm_parameter.bootstrap_admin_password.name
}
