//! Searching service icons by meaning: a word also finds the products and categories it stands for, in the four
//! languages of the interface, so "fila" finds the queue services.

/// Groups of words that point at the same things. A query holding any word of `words` also looks for every term of
/// `finds`, which are matched against an icon's name, category and id.
struct Concept {
    words: &'static [&'static str],
    finds: &'static [&'static str],
}

const CONCEPTS: &[Concept] = &[
    Concept {
        words: &[
            "fila", "filas", "cola", "colas", "coda", "code", "queue", "queues",
        ],
        finds: &[
            "queue",
            "sqs",
            "service bus",
            "pub/sub",
            "pubsub",
            "messaging",
        ],
    },
    Concept {
        words: &[
            "mensagem",
            "mensagens",
            "mensaje",
            "mensajes",
            "messaggio",
            "messaggi",
            "message",
            "messages",
        ],
        finds: &[
            "messaging",
            "sqs",
            "sns",
            "service bus",
            "pub/sub",
            "pubsub",
            "kafka",
            "rabbit",
        ],
    },
    Concept {
        words: &[
            "banco de dados",
            "base de dados",
            "base de datos",
            "banco",
            "database",
            "databases",
            "db",
            "dati",
            "banca dati",
        ],
        finds: &[
            "database", "sql", "rds", "dynamo", "cosmos", "postgres", "mysql", "mongo",
        ],
    },
    Concept {
        words: &[
            "armazenamento",
            "almacenamiento",
            "archiviazione",
            "storage",
            "bucket",
            "arquivos",
            "ficheiro",
        ],
        finds: &["storage", "s3", "blob", "bucket", "disk"],
    },
    Concept {
        words: &[
            "servidor",
            "servidores",
            "servidor virtual",
            "server",
            "servers",
            "computacao",
            "compute",
        ],
        finds: &["compute", "ec2", "virtual machine", "vm", "server"],
    },
    Concept {
        words: &[
            "funcao",
            "funcoes",
            "funcion",
            "funzione",
            "function",
            "serverless",
            "lambda",
        ],
        finds: &["serverless", "lambda", "function"],
    },
    Concept {
        words: &[
            "conteiner",
            "contenedor",
            "contenitore",
            "container",
            "containers",
            "docker",
        ],
        finds: &["container", "kubernetes", "ecs", "eks", "docker"],
    },
    Concept {
        words: &["rede", "redes", "red", "rete", "network", "networking"],
        finds: &["network", "vpc", "subnet", "router", "gateway"],
    },
    Concept {
        words: &[
            "seguranca",
            "seguridad",
            "sicurezza",
            "security",
            "firewall",
        ],
        finds: &["security", "firewall", "waf", "shield", "kms"],
    },
    Concept {
        words: &[
            "identidade",
            "identidad",
            "identita",
            "identity",
            "usuario",
            "usuarios",
            "utente",
            "user",
            "login",
        ],
        finds: &[
            "identity",
            "iam",
            "cognito",
            "active directory",
            "auth",
            "user",
        ],
    },
    Concept {
        words: &[
            "monitoramento",
            "monitoreo",
            "monitoraggio",
            "monitoring",
            "logs",
            "metricas",
            "metrics",
        ],
        finds: &["monitoring", "cloudwatch", "monitor", "logging"],
    },
    Concept {
        words: &[
            "balanceador",
            "balanceador de carga",
            "bilanciatore",
            "load balancer",
            "balancer",
        ],
        finds: &["load balanc", "elb", "alb", "gateway"],
    },
    Concept {
        words: &["cache", "memoria", "redis", "memcached"],
        finds: &["cache", "redis", "memcache", "elasticache"],
    },
    Concept {
        words: &["nuvem", "nube", "nuvola", "cloud"],
        finds: &["cloud"],
    },
    Concept {
        words: &[
            "pagamento",
            "pagamentos",
            "pago",
            "pagamenti",
            "payment",
            "payments",
        ],
        finds: &["payment", "stripe", "paypal", "money"],
    },
    Concept {
        words: &["api", "apis", "gateway"],
        finds: &["api", "gateway"],
    },
    Concept {
        words: &[
            "aprendizado",
            "inteligencia artificial",
            "intelligenza artificiale",
            "ia",
            "ai",
            "ml",
            "machine learning",
        ],
        finds: &["ml", "machine learning", "sagemaker", "ai", "bedrock"],
    },
];

/// `text` lowercased, with accents dropped.
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// A search text, widened to the terms its words stand for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IconQuery {
    terms: Vec<String>,
}

impl IconQuery {
    pub fn new(text: &str) -> Self {
        let text = fold(text.trim());
        if text.is_empty() {
            return Self::default();
        }
        let words: Vec<&str> = text.split_whitespace().collect();
        let names = |concept: &Concept, word: &&str| concept.words.contains(word);
        let mut terms = vec![text.clone()];
        for concept in CONCEPTS {
            let phrase = concept.words.contains(&text.as_str());
            if phrase || words.iter().any(|word| names(concept, word)) {
                terms.extend(concept.finds.iter().map(|term| (*term).to_string()));
            }
        }
        terms.dedup();
        Self { terms }
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// Whether an icon with this `label`, `category` and `id` answers the search; an empty search matches all.
    pub fn matches(&self, label: &str, category: &str, id: &str) -> bool {
        if self.terms.is_empty() {
            return true;
        }
        let label = fold(label);
        self.terms
            .iter()
            .any(|term| label.contains(term) || category.contains(term) || id.contains(term))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_search_matches_every_icon() {
        assert!(IconQuery::new("  ").matches("Amazon EC2", "compute", "aws/ec2"));
    }

    #[test]
    fn fila_finds_the_queue_services_of_every_cloud() {
        let query = IconQuery::new("fila");
        assert!(query.matches("Amazon SQS", "messaging", "aws/sqs"));
        assert!(query.matches("Service Bus", "messaging", "azure/service-bus"));
        assert!(query.matches("Pub/Sub", "messaging", "gcp/pubsub"));
        assert!(!query.matches("Amazon EC2", "compute", "aws/ec2"));
    }

    #[test]
    fn accents_and_case_do_not_matter() {
        let query = IconQuery::new("Segurança");
        assert!(query.matches("AWS WAF", "security", "aws/waf"));
    }

    #[test]
    fn a_plain_word_still_matches_the_name() {
        let query = IconQuery::new("ec2");
        assert!(query.matches("Amazon EC2", "compute", "aws/ec2"));
        assert!(!query.matches("Amazon SQS", "messaging", "aws/sqs"));
    }

    #[test]
    fn a_phrase_in_another_language_finds_the_same_things() {
        let query = IconQuery::new("banco de dados");
        assert!(query.matches("Amazon RDS", "database", "aws/rds"));
    }
}
