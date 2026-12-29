output "dsql_cluster_endpoint" {
  value = "${aws_dsql_cluster.main.identifier}.dsql.${var.aws_region}.on.aws"
}

output "dsql_cluster_arn" {
  value = aws_dsql_cluster.main.arn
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
